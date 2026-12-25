use crate::config::SUPABASE_CONFIG;
use base64::{engine::general_purpose, Engine as _};
use futures::channel::oneshot;
use gloo::storage::{LocalStorage, Storage};
use gloo_net::http::Request;
use js_sys;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use web_sys::window;

const TOKEN_REFRESH_SKEW_SECS: i64 = 60;

type RefreshWaiter = oneshot::Sender<Result<(), String>>;

thread_local! {
    static REFRESH_WAITERS: RefCell<Option<Vec<RefreshWaiter>>> =
        const { RefCell::new(None) };
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub user: User,
}

pub struct AuthService;

impl AuthService {
    const SESSION_KEY: &'static str = "quiz_note_session";

    pub async fn sign_in_with_email(email: &str) -> Result<(), String> {
        let url = format!("{}/auth/v1/otp", SUPABASE_CONFIG.url);

        let location = window()
            .ok_or_else(|| "브라우저 환경을 찾을 수 없습니다.".to_string())?
            .location();
        let protocol = location.protocol().map_err(|_| "프로토콜 조회 실패")?;
        let host = location.host().map_err(|_| "호스트 조회 실패")?;
        let pathname = location.pathname().unwrap_or_else(|_| "/".to_string());
        let redirect_url = format!("{}//{}{}", protocol, host, pathname);

        let body = serde_json::json!({
            "email": email,
            "options": {
                "emailRedirectTo": redirect_url,
            }
        });

        let response = Request::post(&url)
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Content-Type", "application/json")
            .json(&body)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            Ok(())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("Supabase OTP error ({}): {}", status, err_text);
            if status == 429 {
                Err("요청이 너무 많습니다. 잠시 후 다시 시도해주세요.".to_string())
            } else {
                Err("로그인 링크 전송에 실패했습니다. 이메일 주소를 확인해주세요.".to_string())
            }
        }
    }

    pub async fn sign_out() -> Result<(), String> {
        if let Some(session) = Self::get_session() {
            let url = format!("{}/auth/v1/logout", SUPABASE_CONFIG.url);
            let _ = Request::post(&url)
                .header("apikey", SUPABASE_CONFIG.anon_key)
                .header("Authorization", &format!("Bearer {}", session.access_token))
                .send()
                .await;
        }

        LocalStorage::delete(Self::SESSION_KEY);
        if let Some(win) = window() {
            let _ = win.location().reload();
        }
        Ok(())
    }

    pub fn save_session(session: Session) {
        let _ = LocalStorage::set(Self::SESSION_KEY, session);
    }

    pub fn get_session() -> Option<Session> {
        LocalStorage::get(Self::SESSION_KEY).ok()
    }

    pub fn is_authenticated() -> bool {
        !Self::is_token_expired()
    }

    pub fn get_current_user() -> Option<User> {
        Self::get_session().map(|s| s.user)
    }

    pub async fn handle_auth_callback() -> Result<bool, String> {
        let Some(win) = window() else {
            return Ok(false);
        };
        let location = win.location();
        let hash = location.hash().unwrap_or_default();

        if !hash.contains("access_token=") {
            return Ok(false);
        }

        let params: HashMap<String, String> = hash
            .trim_start_matches('#')
            .split('&')
            .filter_map(|pair| {
                let (key, val) = pair.split_once('=')?;
                let decoded_val = js_sys::decode_uri_component(val)
                    .map(String::from)
                    .unwrap_or_else(|_| val.to_string());
                Some((key.to_string(), decoded_val))
            })
            .collect();

        if let (Some(access_token), Some(refresh_token)) =
            (params.get("access_token"), params.get("refresh_token"))
        {
            let user = Self::get_user_info(access_token).await?;
            let session = Session {
                access_token: access_token.clone(),
                refresh_token: refresh_token.clone(),
                user,
            };
            Self::save_session(session);

            // URL 해시에서 토큰 즉시 제거
            let _ = location.set_hash("");
            return Ok(true);
        }

        Ok(false)
    }

    async fn get_user_info(access_token: &str) -> Result<User, String> {
        let url = format!("{}/auth/v1/user", SUPABASE_CONFIG.url);
        let response = Request::get(&url)
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Authorization", &format!("Bearer {}", access_token))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !response.ok() {
            return Err("사용자 정보를 불러오지 못했습니다.".to_string());
        }

        response.json::<User>().await.map_err(|e| e.to_string())
    }

    /// Single-flight token refresh so concurrent requests do not race on
    /// Supabase's single-use refresh token rotation.
    pub async fn refresh_token() -> Result<(), String> {
        let maybe_rx = REFRESH_WAITERS.with(|cell| {
            let mut guard = cell.borrow_mut();
            if let Some(waiters) = guard.as_mut() {
                let (tx, rx) = oneshot::channel();
                waiters.push(tx);
                Some(rx)
            } else {
                *guard = Some(Vec::new());
                None
            }
        });

        if let Some(rx) = maybe_rx {
            return rx
                .await
                .unwrap_or_else(|_| Err("토큰 갱신 대기 중 오류가 발생했습니다.".to_string()));
        }

        let result = Self::perform_token_refresh().await;

        let waiters = REFRESH_WAITERS.with(|cell| cell.borrow_mut().take().unwrap_or_default());
        for waiter in waiters {
            let _ = waiter.send(result.clone());
        }

        result
    }

    async fn perform_token_refresh() -> Result<(), String> {
        let session = Self::get_session().ok_or("No session found")?;
        let url = format!(
            "{}/auth/v1/token?grant_type=refresh_token",
            SUPABASE_CONFIG.url
        );
        let body = serde_json::json!({ "refresh_token": session.refresh_token });

        let response = Request::post(&url)
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Content-Type", "application/json")
            .json(&body)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            let auth_response: serde_json::Value =
                response.json().await.map_err(|e| e.to_string())?;
            if let (Some(access_token), Some(refresh_token)) = (
                auth_response["access_token"].as_str(),
                auth_response["refresh_token"].as_str(),
            ) {
                let mut updated_session = session;
                updated_session.access_token = access_token.to_string();
                updated_session.refresh_token = refresh_token.to_string();
                Self::save_session(updated_session);
                Ok(())
            } else {
                Err("토큰 갱신 응답을 파싱할 수 없습니다.".to_string())
            }
        } else {
            let status = response.status();
            // Clear stored session only on auth rejection, not transient 5xx failures.
            if status == 400 || status == 401 || status == 403 {
                LocalStorage::delete(Self::SESSION_KEY);
            }
            Err("세션이 만료되었습니다. 다시 로그인해주세요.".to_string())
        }
    }

    pub fn is_token_expired() -> bool {
        let session = match Self::get_session() {
            Some(s) => s,
            None => return true,
        };

        let parts: Vec<&str> = session.access_token.split('.').collect();
        if parts.len() != 3 {
            return true;
        }

        let payload = match general_purpose::URL_SAFE_NO_PAD.decode(parts[1]) {
            Ok(p) => p,
            Err(_) => return true,
        };

        let claims: serde_json::Value = match serde_json::from_slice(&payload) {
            Ok(c) => c,
            Err(_) => return true,
        };

        claims["exp"]
            .as_i64()
            .map(|exp| (js_sys::Date::now() / 1000.0) as i64 >= exp - TOKEN_REFRESH_SKEW_SECS)
            .unwrap_or(true)
    }
}
