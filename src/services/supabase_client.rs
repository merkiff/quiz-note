use crate::config::SUPABASE_CONFIG;
use crate::models::{Certificate, Question, QuestionOption};
use crate::services::AuthService;
use gloo_net::http::{Request, RequestBuilder};
use js_sys::encode_uri_component;
use serde_json::json;
use uuid::Uuid;

#[derive(Clone)]
pub struct SupabaseClient;

impl SupabaseClient {
    pub fn new() -> Self {
        Self {}
    }

    fn validate_uuid(id: &str) -> Result<String, String> {
        let parsed = Uuid::parse_str(id.trim())
            .map_err(|_| "유효하지 않은 식별자 형식입니다.".to_string())?;
        Ok(parsed.to_string())
    }

    fn encode_id(id: &str) -> Result<String, String> {
        let canonical = Self::validate_uuid(id)?;
        Ok(String::from(encode_uri_component(&canonical)))
    }

    async fn get_auth_header_string(&self) -> Result<String, String> {
        if AuthService::is_token_expired() {
            log::info!("Token expired, refreshing...");
            AuthService::refresh_token().await?;
        }
        AuthService::get_session()
            .map(|session| format!("Bearer {}", session.access_token))
            .ok_or_else(|| "로그인이 필요합니다".to_string())
    }

    async fn request_builder(&self, method: &str, url: &str) -> Result<RequestBuilder, String> {
        let auth_header = self.get_auth_header_string().await?;

        let builder = match method {
            "GET" => Request::get(url),
            "POST" => Request::post(url),
            "PATCH" => Request::patch(url),
            "DELETE" => Request::delete(url),
            _ => return Err("Unsupported HTTP method".to_string()),
        };

        Ok(builder
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Authorization", &auth_header))
    }

    // --- Certificate CRUD ---
    pub async fn get_all_certificates(&self) -> Result<Vec<Certificate>, String> {
        let url = format!("{}/rest/v1/certificates?select=*", SUPABASE_CONFIG.url);
        let response = self
            .request_builder("GET", &url)
            .await?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            response.json().await.map_err(|e| e.to_string())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("get_all_certificates failed ({}): {}", status, err_text);
            Err(format!("자격증 불러오기 실패 (HTTP {})", status))
        }
    }

    pub async fn get_certificate_by_id(&self, id: &str) -> Result<Certificate, String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!(
            "{}/rest/v1/certificates?id=eq.{}&select=*&limit=1",
            SUPABASE_CONFIG.url, encoded_id
        );
        let response = self
            .request_builder("GET", &url)
            .await?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            let mut certs: Vec<Certificate> = response.json().await.map_err(|e| e.to_string())?;
            certs
                .pop()
                .ok_or_else(|| "해당 자격증을 찾을 수 없습니다.".to_string())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("get_certificate_by_id failed ({}): {}", status, err_text);
            Err(format!("자격증 불러오기 실패 (HTTP {})", status))
        }
    }

    pub async fn create_certificate(&self, cert: &Certificate) -> Result<(), String> {
        let url = format!("{}/rest/v1/certificates", SUPABASE_CONFIG.url);
        let response = self
            .request_builder("POST", &url)
            .await?
            .header("Content-Type", "application/json")
            .json(cert)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            Ok(())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("create_certificate failed ({}): {}", status, err_text);
            Err(format!("자격증 생성 실패 (HTTP {})", status))
        }
    }

    pub async fn update_certificate(
        &self,
        id: &str,
        name: &str,
        description: &str,
    ) -> Result<(), String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!(
            "{}/rest/v1/certificates?id=eq.{}",
            SUPABASE_CONFIG.url, encoded_id
        );
        let body = json!({
            "name": name,
            "description": description
        });
        let response = self
            .request_builder("PATCH", &url)
            .await?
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
            log::error!("update_certificate failed ({}): {}", status, err_text);
            Err(format!("자격증 수정 실패 (HTTP {})", status))
        }
    }

    pub async fn delete_certificate(&self, id: &str) -> Result<(), String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!(
            "{}/rest/v1/certificates?id=eq.{}",
            SUPABASE_CONFIG.url, encoded_id
        );
        let response = self
            .request_builder("DELETE", &url)
            .await?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            Ok(())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("delete_certificate failed ({}): {}", status, err_text);
            Err(format!("자격증 삭제 실패 (HTTP {})", status))
        }
    }

    // --- Question & Option CRUD ---
    pub async fn get_questions_by_certificate(
        &self,
        cert_id: &str,
    ) -> Result<Vec<Question>, String> {
        let encoded_cert_id = Self::encode_id(cert_id)?;
        let page_size: usize = 1000;
        let mut offset: usize = 0;
        let mut all_questions: Vec<Question> = Vec::new();

        loop {
            let end = offset + page_size - 1;
            let url = format!(
                "{}/rest/v1/questions?certificate_id=eq.{}&select=*,question_options(*)&order=created_at.desc,id.asc",
                SUPABASE_CONFIG.url, encoded_cert_id
            );
            let response = self
                .request_builder("GET", &url)
                .await?
                .header("Range-Unit", "items")
                .header("Range", &format!("{}-{}", offset, end))
                .send()
                .await
                .map_err(|e| e.to_string())?;

            if !response.ok() {
                let status = response.status();
                let err_text = response.text().await.unwrap_or_default();
                log::error!(
                    "get_questions_by_certificate failed ({}): {}",
                    status,
                    err_text
                );
                return Err(format!("문제 불러오기 실패 (HTTP {})", status));
            }

            let mut batch: Vec<Question> = response.json().await.map_err(|e| e.to_string())?;
            let batch_len = batch.len();
            for q in &mut batch {
                q.options.sort_by_key(|opt| opt.display_order);
            }
            all_questions.extend(batch);

            if batch_len < page_size {
                break;
            }
            offset += page_size;
        }

        Ok(all_questions)
    }

    pub async fn get_question_by_id(&self, id: &str) -> Result<Question, String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!(
            "{}/rest/v1/questions?id=eq.{}&select=*,question_options(*)",
            SUPABASE_CONFIG.url, encoded_id
        );
        let response = self
            .request_builder("GET", &url)
            .await?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            let mut questions: Vec<Question> = response.json().await.map_err(|e| e.to_string())?;
            if let Some(mut q) = questions.pop() {
                q.options.sort_by_key(|opt| opt.display_order);
                Ok(q)
            } else {
                Err("문제를 찾을 수 없습니다.".to_string())
            }
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("get_question_by_id failed ({}): {}", status, err_text);
            Err(format!("문제 불러오기 실패 (HTTP {})", status))
        }
    }

    async fn insert_options(
        &self,
        auth_header: &str,
        options: &[QuestionOption],
    ) -> Result<(), String> {
        if options.is_empty() {
            return Ok(());
        }
        let url = format!("{}/rest/v1/question_options", SUPABASE_CONFIG.url);
        let response = Request::post(&url)
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Authorization", auth_header)
            .header("Content-Type", "application/json")
            .json(options)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !response.ok() {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("insert_options failed ({}): {}", status, err_text);
            return Err(format!("보기 생성/수정 실패 (HTTP {})", status));
        }
        Ok(())
    }

    pub async fn create_question(&self, question: &Question) -> Result<(), String> {
        let auth_header = self.get_auth_header_string().await?;
        let q_url = format!("{}/rest/v1/questions", SUPABASE_CONFIG.url);

        let q_body = json!({
            "id": question.id,
            "certificate_id": question.certificate_id,
            "content": question.content,
            "explanation": question.explanation,
            "is_bookmarked": question.is_bookmarked,
            "tags": question.tags
        });

        let q_res = Request::post(&q_url)
            .header("apikey", SUPABASE_CONFIG.anon_key)
            .header("Authorization", &auth_header)
            .header("Content-Type", "application/json")
            .json(&q_body)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !q_res.ok() {
            let status = q_res.status();
            let err_text = q_res.text().await.unwrap_or_default();
            log::error!("create_question failed ({}): {}", status, err_text);
            return Err(format!("문제 생성 실패 (HTTP {})", status));
        }

        let options_with_id: Vec<QuestionOption> = question
            .options
            .iter()
            .map(|opt| {
                let mut new_opt = opt.clone();
                new_opt.question_id = question.id.clone();
                new_opt
            })
            .collect();
        self.insert_options(&auth_header, &options_with_id).await
    }

    pub async fn update_question(&self, question: &Question) -> Result<(), String> {
        let question_id = Self::validate_uuid(&question.id)?;
        let options_with_id: Vec<QuestionOption> = question
            .options
            .iter()
            .map(|opt| {
                let mut new_opt = opt.clone();
                new_opt.question_id = question_id.clone();
                new_opt
            })
            .collect();

        let url = format!(
            "{}/rest/v1/rpc/update_question_with_options",
            SUPABASE_CONFIG.url
        );
        let body = json!({
            "p_question_id": question_id,
            "p_content": question.content,
            "p_explanation": question.explanation,
            "p_options": options_with_id,
            "p_tags": question.tags,
            "p_is_bookmarked": question.is_bookmarked
        });

        let response = self
            .request_builder("POST", &url)
            .await?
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
            log::error!("update_question RPC failed ({}): {}", status, err_text);
            Err(format!("문제 업데이트 실패 (HTTP {})", status))
        }
    }

    pub async fn increment_question_stats(
        &self,
        id: &str,
        is_correct: bool,
    ) -> Result<(), String> {
        let question_id = Self::validate_uuid(id)?;
        let url = format!(
            "{}/rest/v1/rpc/increment_question_stats",
            SUPABASE_CONFIG.url
        );
        let body = json!({
            "p_question_id": question_id,
            "p_is_correct": is_correct
        });
        let response = self
            .request_builder("POST", &url)
            .await?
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
            log::error!(
                "increment_question_stats RPC failed ({}): {}",
                status,
                err_text
            );
            Err(format!("문제 통계 업데이트 실패 (HTTP {})", status))
        }
    }

    pub async fn set_question_bookmarked(
        &self,
        id: &str,
        is_bookmarked: bool,
    ) -> Result<(), String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!("{}/rest/v1/questions?id=eq.{}", SUPABASE_CONFIG.url, encoded_id);
        let body = json!({ "is_bookmarked": is_bookmarked });
        let response = self
            .request_builder("PATCH", &url)
            .await?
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
            log::error!("set_question_bookmarked failed ({}): {}", status, err_text);
            Err(format!("북마크 업데이트 실패 (HTTP {})", status))
        }
    }

    pub async fn delete_question(&self, id: &str) -> Result<(), String> {
        let encoded_id = Self::encode_id(id)?;
        let url = format!("{}/rest/v1/questions?id=eq.{}", SUPABASE_CONFIG.url, encoded_id);
        let response = self
            .request_builder("DELETE", &url)
            .await?
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if response.ok() {
            Ok(())
        } else {
            let status = response.status();
            let err_text = response.text().await.unwrap_or_default();
            log::error!("delete_question failed ({}): {}", status, err_text);
            Err(format!("문제 삭제 실패 (HTTP {})", status))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SupabaseClient;

    #[test]
    fn validate_uuid_accepts_canonical_and_uppercase_uuid() {
        let id = "550e8400-e29b-41d4-a716-446655440000";
        assert_eq!(SupabaseClient::validate_uuid(id).unwrap(), id);
        assert_eq!(
            SupabaseClient::validate_uuid("  550E8400-E29B-41D4-A716-446655440000  ").unwrap(),
            id
        );
    }

    #[test]
    fn validate_uuid_rejects_query_injection_and_invalid_values() {
        assert!(SupabaseClient::validate_uuid("").is_err());
        assert!(SupabaseClient::validate_uuid("not-a-uuid").is_err());
        assert!(
            SupabaseClient::validate_uuid("550e8400-e29b-41d4-a716-446655440000&select=*").is_err()
        );
        assert!(SupabaseClient::validate_uuid("1 OR 1=1").is_err());
    }
}
