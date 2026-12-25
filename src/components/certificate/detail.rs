use crate::components::question::QuestionList;
use crate::components::{CertificateForm, ConfirmModal};
use crate::models::Certificate;
use crate::routes::Route;
use crate::services::CertificateService;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

#[derive(Properties, PartialEq)]
pub struct CertificateDetailProps {
    pub id: String,
}

#[function_component(CertificateDetail)]
pub fn certificate_detail(props: &CertificateDetailProps) -> Html {
    let certificate = use_state(|| None::<Certificate>);
    let show_edit = use_state(|| false);
    let show_delete_modal = use_state(|| false);
    let navigator = use_navigator();
    let error = use_state(|| None::<String>);
    let is_loading = use_state(|| true);
    let reload_nonce = use_state(|| 0u32);

    {
        let certificate = certificate.clone();
        let error = error.clone();
        let is_loading = is_loading.clone();
        let id = props.id.clone();
        let nonce = *reload_nonce;

        use_effect_with((id, nonce), move |(id, _)| {
            let id = id.clone();
            let certificate = certificate.clone();
            let error = error.clone();
            let is_loading = is_loading.clone();

            spawn_local(async move {
                is_loading.set(true);
                error.set(None);
                match CertificateService::get_by_id(&id).await {
                    Ok(cert) => certificate.set(Some(cert)),
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
            || ()
        });
    }

    let on_confirm_delete = {
        let cert_handle = certificate.clone();
        let navigator = navigator.clone();
        let error = error.clone();
        let show_delete_modal = show_delete_modal.clone();
        Callback::from(move |_| {
            show_delete_modal.set(false);
            if let Some(c) = &*cert_handle {
                let id = c.id.clone();
                let navigator = navigator.clone();
                let error = error.clone();
                spawn_local(async move {
                    if let Err(e) = CertificateService::delete(&id).await {
                        error.set(Some(e));
                    } else if let Some(nav) = navigator {
                        nav.push(&Route::Certificates);
                    }
                });
            }
        })
    };

    let on_edit_submit = {
        let show_edit = show_edit.clone();
        let reload_nonce = reload_nonce.clone();
        Callback::from(move |_| {
            show_edit.set(false);
            reload_nonce.set(*reload_nonce + 1);
        })
    };

    let delete_msg = certificate
        .as_ref()
        .map(|c| {
            format!(
                "[{}] 자격증과 관련된 모든 문제가 함께 삭제됩니다.\n정말 삭제하시겠습니까?",
                c.name
            )
        })
        .unwrap_or_default();

    html! {
        <div class="px-4 py-5 sm:p-6">
            <ConfirmModal
                open={*show_delete_modal}
                title="자격증 삭제"
                message={delete_msg}
                confirm_label="삭제"
                on_confirm={on_confirm_delete}
                on_cancel={let show_delete_modal = show_delete_modal.clone(); Callback::from(move |_| show_delete_modal.set(false))}
            />

            {if *is_loading {
                html! { <div class="text-center py-12 text-gray-500">{"정보를 불러오는 중..."}</div> }
            } else if let Some(err) = &*error {
                html! { <div class="text-red-600 text-center py-12">{format!("오류: {}", err)}</div> }
            } else if let Some(cert) = &*certificate {
                html! {
                    <>
                        if *show_edit {
                            <div class="mb-6">
                                <CertificateForm
                                    certificate={Some(cert.clone())}
                                    on_submit={on_edit_submit}
                                    on_cancel={let show_edit = show_edit.clone(); Callback::from(move |_| show_edit.set(false))}
                                />
                            </div>
                        }

                        <div class="bg-white shadow overflow-hidden sm:rounded-lg mb-6">
                            <div class="px-4 py-5 sm:px-6 flex justify-between items-start gap-4">
                                <div>
                                    <h3 class="text-lg leading-6 font-medium text-gray-900">
                                        {&cert.name}
                                    </h3>
                                    <p class="mt-1 max-w-2xl text-sm text-gray-500">
                                        {&cert.description}
                                    </p>
                                </div>
                                <button
                                    onclick={let show_edit = show_edit.clone(); move |_| show_edit.set(!*show_edit)}
                                    class="shrink-0 text-sm text-gray-600 hover:text-gray-900 border border-gray-300 rounded-md px-3 py-1.5"
                                >
                                    {if *show_edit { "편집 닫기" } else { "정보 수정" }}
                                </button>
                            </div>
                            <div class="border-t border-gray-200">
                                <dl>
                                    <div class="bg-gray-50 px-4 py-4 sm:grid sm:grid-cols-3 sm:gap-4 sm:px-6">
                                        <dt class="text-sm font-medium text-gray-500">{"문제 수"}</dt>
                                        <dd class="mt-1 text-sm text-gray-900 sm:mt-0 sm:col-span-2">{cert.question_count}</dd>
                                    </div>
                                    <div class="bg-white px-4 py-4 sm:grid sm:grid-cols-3 sm:gap-4 sm:px-6">
                                        <dt class="text-sm font-medium text-gray-500">{"생성일"}</dt>
                                        <dd class="mt-1 text-sm text-gray-900 sm:mt-0 sm:col-span-2">{cert.created_at.format("%Y-%m-%d").to_string()}</dd>
                                    </div>
                                </dl>
                            </div>
                            <div class="px-4 py-3 bg-gray-50 text-right sm:px-6 flex flex-wrap justify-end gap-2">
                                <Link<Route> to={Route::Quiz { certificate_id: cert.id.clone() }} classes="inline-flex justify-center py-2 px-4 border border-transparent shadow-sm text-sm font-medium rounded-md text-white bg-green-600 hover:bg-green-700">
                                    {"문제 풀기"}
                                </Link<Route>>
                                <Link<Route> to={Route::NewQuestionForCertificate { certificate_id: cert.id.clone() }} classes="inline-flex justify-center py-2 px-4 border border-transparent shadow-sm text-sm font-medium rounded-md text-white bg-blue-600 hover:bg-blue-700">
                                    {"문제 추가"}
                                </Link<Route>>
                                <button
                                    onclick={let show_delete_modal = show_delete_modal.clone(); move |_| show_delete_modal.set(true)}
                                    class="inline-flex justify-center py-2 px-4 border border-transparent shadow-sm text-sm font-medium rounded-md text-white bg-red-600 hover:bg-red-700"
                                >
                                    {"삭제"}
                                </button>
                            </div>
                        </div>

                        <div class="bg-white shadow sm:rounded-lg p-6">
                            <QuestionList certificate_id={cert.id.clone()} />
                        </div>
                    </>
                }
            } else {
                html! {
                    <div class="text-center py-12">
                        <p class="text-gray-500">{"자격증을 찾을 수 없습니다."}</p>
                        <Link<Route> to={Route::Certificates}>
                            <button class="mt-4 text-blue-600 hover:text-blue-900">
                                {"목록으로 돌아가기"}
                            </button>
                        </Link<Route>>
                    </div>
                }
            }}
        </div>
    }
}
