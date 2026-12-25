use crate::components::{CertificateForm, ConfirmModal};
use crate::models::Certificate;
use crate::routes::Route;
use crate::services::CertificateService;
use wasm_bindgen_futures::spawn_local;
use yew::prelude::*;
use yew_router::prelude::*;

#[function_component(CertificateList)]
pub fn certificate_list() -> Html {
    let certificates = use_state(Vec::<Certificate>::new);
    let show_form = use_state(|| false);
    let editing_cert = use_state(|| None::<Certificate>);
    let pending_delete = use_state(|| None::<(String, String)>);
    let error = use_state(|| None::<String>);
    let is_loading = use_state(|| true);

    let load_certificates = {
        let certificates = certificates.clone();
        let error = error.clone();
        let is_loading = is_loading.clone();
        Callback::from(move |_| {
            let certificates = certificates.clone();
            let error = error.clone();
            let is_loading = is_loading.clone();
            spawn_local(async move {
                is_loading.set(true);
                error.set(None);
                match CertificateService::get_all().await {
                    Ok(certs) => certificates.set(certs),
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
        })
    };

    {
        let load_certificates = load_certificates.clone();
        use_effect_with((), move |_| {
            load_certificates.emit(());
            || ()
        });
    }

    let on_confirm_delete = {
        let certificates = certificates.clone();
        let error = error.clone();
        let pending_delete = pending_delete.clone();
        Callback::from(move |_| {
            if let Some((id, _)) = (*pending_delete).clone() {
                let certificates = certificates.clone();
                let error = error.clone();
                pending_delete.set(None);
                spawn_local(async move {
                    if let Err(e) = CertificateService::delete(&id).await {
                        error.set(Some(e));
                    } else {
                        certificates.set(
                            certificates
                                .iter()
                                .filter(|c| c.id != id)
                                .cloned()
                                .collect(),
                        );
                    }
                });
            }
        })
    };

    let on_form_submit = {
        let show_form = show_form.clone();
        let editing_cert = editing_cert.clone();
        let load_certificates = load_certificates.clone();
        Callback::from(move |_| {
            show_form.set(false);
            editing_cert.set(None);
            load_certificates.emit(());
        })
    };

    let on_form_cancel = {
        let show_form = show_form.clone();
        let editing_cert = editing_cert.clone();
        Callback::from(move |_| {
            show_form.set(false);
            editing_cert.set(None);
        })
    };

    let delete_message = pending_delete
        .as_ref()
        .map(|(_, name)| {
            format!(
                "[{}] 자격증과 관련된 모든 문제가 함께 삭제됩니다.\n정말 삭제하시겠습니까?",
                name
            )
        })
        .unwrap_or_default();

    html! {
        <div class="px-4 py-5 sm:p-6">
            <ConfirmModal
                open={pending_delete.is_some()}
                title="자격증 삭제"
                message={delete_message}
                confirm_label="삭제"
                on_confirm={on_confirm_delete}
                on_cancel={let pending_delete = pending_delete.clone(); Callback::from(move |_| pending_delete.set(None))}
            />

            <div class="flex justify-between items-center mb-6">
                <h2 class="text-2xl font-bold text-gray-900">{"자격증 관리"}</h2>
                <button
                    onclick={{
                        let show_form = show_form.clone();
                        let editing_cert = editing_cert.clone();
                        move |_| {
                            editing_cert.set(None);
                            show_form.set(!*show_form);
                        }
                    }}
                    class="bg-blue-600 text-white px-4 py-2 rounded-md hover:bg-blue-700 transition text-sm font-medium"
                >
                    {if *show_form && editing_cert.is_none() { "취소" } else { "새 자격증 추가" }}
                </button>
            </div>

            if *show_form || editing_cert.is_some() {
                <div class="mb-6">
                    <CertificateForm
                        certificate={(*editing_cert).clone()}
                        on_submit={on_form_submit}
                        on_cancel={on_form_cancel}
                    />
                </div>
            }

            {if *is_loading {
                html! { <div class="text-center py-12 text-gray-500">{"목록을 불러오는 중..."}</div> }
            } else if let Some(err) = &*error {
                html! { <div class="text-red-600 text-center py-12">{format!("오류가 발생했습니다: {}", err)}</div> }
            } else if certificates.is_empty() {
                html! {
                    <div class="text-center py-12">
                        <p class="text-gray-500">{"등록된 자격증이 없습니다."}</p>
                        <p class="text-gray-500 mt-2">{"새 자격증을 추가해보세요!"}</p>
                    </div>
                }
            } else {
                html! {
                    <div class="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
                        {for certificates.iter().map(|cert| {
                            let cert_clone = cert.clone();
                            let cert_id = cert.id.clone();
                            let cert_name = cert.name.clone();
                            let pending_delete = pending_delete.clone();
                            let editing_cert = editing_cert.clone();
                            let show_form = show_form.clone();

                            html! {
                                <div key={cert.id.clone()} class="bg-white overflow-hidden shadow rounded-lg flex flex-col">
                                    <div class="px-4 py-5 sm:p-6 flex-1">
                                        <h3 class="text-lg font-medium text-gray-900">
                                            {&cert.name}
                                        </h3>
                                        <p class="mt-1 text-sm text-gray-600">
                                            {&cert.description}
                                        </p>
                                        <div class="mt-3 text-sm text-gray-500">
                                            {format!("문제 수: {}", cert.question_count)}
                                        </div>
                                    </div>
                                    <div class="px-4 py-3 bg-gray-50 flex flex-wrap gap-3 items-center">
                                        <Link<Route> to={Route::Quiz { certificate_id: cert.id.clone() }}>
                                            <button class="text-green-600 hover:text-green-800 text-sm font-medium">
                                                {"퀴즈 풀기"}
                                            </button>
                                        </Link<Route>>
                                        <Link<Route> to={Route::CertificateDetail { id: cert.id.clone() }}>
                                            <button class="text-blue-600 hover:text-blue-900 text-sm font-medium">
                                                {"상세보기"}
                                            </button>
                                        </Link<Route>>
                                        <button
                                            onclick={move |_| {
                                                show_form.set(false);
                                                editing_cert.set(Some(cert_clone.clone()));
                                            }}
                                            class="text-gray-600 hover:text-gray-900 text-sm font-medium"
                                        >
                                            {"수정"}
                                        </button>
                                        <button
                                            onclick={move |_| pending_delete.set(Some((cert_id.clone(), cert_name.clone())))}
                                            class="text-red-600 hover:text-red-900 text-sm font-medium"
                                        >
                                            {"삭제"}
                                        </button>
                                    </div>
                                </div>
                            }
                        })}
                    </div>
                }
            }}
        </div>
    }
}
