use crate::models::Certificate;
use crate::routes::Route;
use crate::services::{AuthService, CertificateService, QuestionService};
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

#[derive(Clone, PartialEq)]
struct CertStats {
    cert: Certificate,
    total_questions: usize,
    attempted_questions: usize,
    total_attempts: u32,
    total_correct: u32,
    bookmarked_count: usize,
}

impl CertStats {
    fn progress_pct(&self) -> usize {
        (self.attempted_questions * 100)
            .checked_div(self.total_questions)
            .unwrap_or(0)
    }

    fn accuracy_pct(&self) -> Option<u32> {
        (self.total_correct * 100).checked_div(self.total_attempts)
    }
}

#[function_component(Home)]
pub fn home() -> Html {
    let user = AuthService::get_current_user();
    let stats = use_state(Vec::<CertStats>::new);
    let is_loading = use_state(|| true);
    let error = use_state(|| None::<String>);

    {
        let stats = stats.clone();
        let is_loading = is_loading.clone();
        let error = error.clone();
        use_effect_with((), move |_| {
            spawn_local(async move {
                is_loading.set(true);
                error.set(None);
                match CertificateService::get_all().await {
                    Ok(certs) => {
                        let mut result = Vec::with_capacity(certs.len());
                        for cert in certs {
                            let questions = QuestionService::get_by_certificate(&cert.id)
                                .await
                                .unwrap_or_default();
                            let total_questions = questions.len();
                            let attempted_questions =
                                questions.iter().filter(|q| q.attempt_count > 0).count();
                            let total_attempts: u32 =
                                questions.iter().map(|q| q.attempt_count).sum();
                            let total_correct: u32 =
                                questions.iter().map(|q| q.correct_count).sum();
                            let bookmarked_count =
                                questions.iter().filter(|q| q.is_bookmarked).count();
                            result.push(CertStats {
                                cert,
                                total_questions,
                                attempted_questions,
                                total_attempts,
                                total_correct,
                                bookmarked_count,
                            });
                        }
                        stats.set(result);
                    }
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
            || ()
        });
    }

    let total_certs = stats.len();
    let total_questions: usize = stats.iter().map(|s| s.total_questions).sum();
    let total_attempted_q: usize = stats.iter().map(|s| s.attempted_questions).sum();
    let total_attempts: u32 = stats.iter().map(|s| s.total_attempts).sum();
    let total_correct: u32 = stats.iter().map(|s| s.total_correct).sum();
    let total_bookmarked: usize = stats.iter().map(|s| s.bookmarked_count).sum();
    let overall_progress = (total_attempted_q * 100)
        .checked_div(total_questions)
        .unwrap_or(0);
    let overall_accuracy = (total_correct * 100).checked_div(total_attempts);

    html! {
        <div class="px-4 py-5 sm:p-6 space-y-8">
            <div class="flex flex-col sm:flex-row sm:items-end sm:justify-between gap-2">
                <div>
                    <h2 class="text-2xl sm:text-3xl font-bold text-gray-900">
                        {"학습 대시보드"}
                    </h2>
                    {if let Some(user) = user {
                        html! {
                            <p class="mt-1 text-sm text-gray-500">
                                {format!("{} 님, 오늘도 꾸준히 복습해보세요.", user.email)}
                            </p>
                        }
                    } else {
                        html! {}
                    }}
                </div>
            </div>

            // 상단 요약 지표 카드
            <div class="grid grid-cols-2 lg:grid-cols-4 gap-4">
                <div class="bg-white shadow rounded-lg p-5">
                    <p class="text-xs font-medium text-gray-500 uppercase tracking-wide">{"자격증"}</p>
                    <p class="mt-2 text-2xl font-bold text-gray-900">{format!("{}개", total_certs)}</p>
                </div>
                <div class="bg-white shadow rounded-lg p-5">
                    <p class="text-xs font-medium text-gray-500 uppercase tracking-wide">{"등록 문제"}</p>
                    <p class="mt-2 text-2xl font-bold text-gray-900">{format!("{}문제", total_questions)}</p>
                    <p class="mt-1 text-xs text-gray-500">{format!("풀이 완료 {}개 ({}%)", total_attempted_q, overall_progress)}</p>
                </div>
                <div class="bg-white shadow rounded-lg p-5">
                    <p class="text-xs font-medium text-gray-500 uppercase tracking-wide">{"평균 정답률"}</p>
                    <p class="mt-2 text-2xl font-bold text-blue-600">
                        {match overall_accuracy {
                            Some(acc) => format!("{}%", acc),
                            None => "-".to_string(),
                        }}
                    </p>
                    <p class="mt-1 text-xs text-gray-500">{format!("총 {}회 시도", total_attempts)}</p>
                </div>
                <div class="bg-white shadow rounded-lg p-5">
                    <p class="text-xs font-medium text-gray-500 uppercase tracking-wide">{"북마크"}</p>
                    <p class="mt-2 text-2xl font-bold text-amber-500">{format!("★ {}", total_bookmarked)}</p>
                    <p class="mt-1 text-xs text-gray-500">{"집중 복습 표시"}</p>
                </div>
            </div>

            // 자격증별 진척률 카드
            <div>
                <div class="flex items-center justify-between mb-4">
                    <h3 class="text-lg font-semibold text-gray-900">{"내 자격증 학습 현황"}</h3>
                    <Link<Route> to={Route::Certificates} classes="text-sm text-blue-600 hover:text-blue-800 font-medium">
                        {"전체 관리 →"}
                    </Link<Route>>
                </div>

                {if *is_loading {
                    html! { <div class="bg-white shadow rounded-lg p-8 text-center text-gray-500">{"학습 통계를 불러오는 중..."}</div> }
                } else if let Some(err) = &*error {
                    html! { <div class="bg-red-50 border border-red-200 rounded-lg p-4 text-sm text-red-700">{format!("오류: {}", err)}</div> }
                } else if stats.is_empty() {
                    html! {
                        <div class="bg-white shadow rounded-lg p-8 text-center space-y-3">
                            <p class="text-gray-500">{"아직 등록된 자격증이 없습니다."}</p>
                            <Link<Route> to={Route::Certificates} classes="inline-block bg-blue-600 text-white px-4 py-2 rounded-md text-sm hover:bg-blue-700">
                                {"첫 자격증 만들기"}
                            </Link<Route>>
                        </div>
                    }
                } else {
                    html! {
                        <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                            {for stats.iter().map(|s| {
                                let progress = s.progress_pct();
                                let acc_badge = match s.accuracy_pct() {
                                    Some(acc) if acc >= 80 => ("bg-green-100 text-green-800", format!("정답률 {}%", acc)),
                                    Some(acc) if acc >= 50 => ("bg-amber-100 text-amber-800", format!("정답률 {}%", acc)),
                                    Some(acc) => ("bg-red-100 text-red-800", format!("정답률 {}%", acc)),
                                    None => ("bg-gray-100 text-gray-600", "미풀이".to_string()),
                                };
                                html! {
                                    <div key={s.cert.id.clone()} class="bg-white shadow rounded-lg p-5 space-y-4">
                                        <div class="flex items-start justify-between gap-2">
                                            <div>
                                                <h4 class="text-base font-semibold text-gray-900">{&s.cert.name}</h4>
                                                if !s.cert.description.is_empty() {
                                                    <p class="text-xs text-gray-500 mt-0.5">{&s.cert.description}</p>
                                                }
                                            </div>
                                            <span class={format!("shrink-0 inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-medium {}", acc_badge.0)}>
                                                {acc_badge.1}
                                            </span>
                                        </div>

                                        <div>
                                            <div class="flex justify-between text-xs text-gray-500 mb-1">
                                                <span>{format!("진척률 {}% ({}/{})", progress, s.attempted_questions, s.total_questions)}</span>
                                                if s.bookmarked_count > 0 {
                                                    <span class="text-amber-600 font-medium">{format!("★ {}", s.bookmarked_count)}</span>
                                                }
                                            </div>
                                            <div class="w-full bg-gray-200 rounded-full h-2">
                                                <div class="bg-blue-600 h-2 rounded-full transition-all" style={format!("width: {}%", progress)} />
                                            </div>
                                        </div>

                                        <div class="flex flex-wrap gap-2 pt-1">
                                            <Link<Route> to={Route::Quiz { certificate_id: s.cert.id.clone() }}
                                                classes="inline-flex items-center px-3 py-1.5 rounded-md text-xs font-medium text-white bg-green-600 hover:bg-green-700">
                                                {"퀴즈 풀기"}
                                            </Link<Route>>
                                            <Link<Route> to={Route::NewQuestionForCertificate { certificate_id: s.cert.id.clone() }}
                                                classes="inline-flex items-center px-3 py-1.5 rounded-md text-xs font-medium text-blue-700 bg-blue-50 hover:bg-blue-100">
                                                {"+ 문제 추가"}
                                            </Link<Route>>
                                            <Link<Route> to={Route::CertificateDetail { id: s.cert.id.clone() }}
                                                classes="inline-flex items-center px-3 py-1.5 rounded-md text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200">
                                                {"문제 목록"}
                                            </Link<Route>>
                                        </div>
                                    </div>
                                }
                            })}
                        </div>
                    }
                }}
            </div>

            // 빠른 이동 카드
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-4">
                <Link<Route> to={Route::Certificates} classes="block bg-white shadow rounded-lg p-5 hover:shadow-md transition">
                    <dt class="text-base font-medium text-gray-900">{"자격증 관리"}</dt>
                    <dd class="text-gray-500 text-sm mt-1">{"자격증을 추가, 수정, 삭제하세요"}</dd>
                </Link<Route>>
                <Link<Route> to={Route::NewQuestion} classes="block bg-white shadow rounded-lg p-5 hover:shadow-md transition">
                    <dt class="text-base font-medium text-gray-900">{"새 문제 작성"}</dt>
                    <dd class="text-gray-500 text-sm mt-1">{"마크다운·코드·태그로 문제를 추가하세요"}</dd>
                </Link<Route>>
                <Link<Route> to={Route::Data} classes="block bg-white shadow rounded-lg p-5 hover:shadow-md transition">
                    <dt class="text-base font-medium text-gray-900">{"데이터 백업/복원"}</dt>
                    <dd class="text-gray-500 text-sm mt-1">{"JSON 파일로 내보내거나 가져오세요"}</dd>
                </Link<Route>>
            </div>
        </div>
    }
}
