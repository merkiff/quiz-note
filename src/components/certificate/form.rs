use crate::models::Certificate;
use crate::services::CertificateService;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlInputElement;
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct CertificateFormProps {
    #[prop_or_default]
    pub certificate: Option<Certificate>,
    pub on_submit: Callback<()>,
    pub on_cancel: Callback<()>,
}

#[function_component(CertificateForm)]
pub fn certificate_form(props: &CertificateFormProps) -> Html {
    let initial_name = props
        .certificate
        .as_ref()
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let initial_desc = props
        .certificate
        .as_ref()
        .map(|c| c.description.clone())
        .unwrap_or_default();
    let edit_id = props.certificate.as_ref().map(|c| c.id.clone());
    let is_edit = edit_id.is_some();

    let name = use_state(|| initial_name);
    let description = use_state(|| initial_desc);
    let error = use_state(|| None::<String>);
    let is_loading = use_state(|| false);

    {
        let name = name.clone();
        let description = description.clone();
        let cert_prop = props.certificate.clone();
        use_effect_with(cert_prop, move |cert| {
            if let Some(c) = cert {
                name.set(c.name.clone());
                description.set(c.description.clone());
            } else {
                name.set(String::new());
                description.set(String::new());
            }
            || ()
        });
    }

    let on_name_input = {
        let name = name.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            name.set(input.value());
        })
    };

    let on_desc_input = {
        let description = description.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            description.set(input.value());
        })
    };

    let on_submit = {
        let name = name.clone();
        let description = description.clone();
        let on_submit_prop = props.on_submit.clone();
        let error = error.clone();
        let is_loading = is_loading.clone();

        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let name_val = (*name).trim().to_string();
            let desc_val = (*description).trim().to_string();

            if name_val.is_empty() {
                error.set(Some("자격증 이름을 입력해주세요.".to_string()));
                return;
            }

            let on_submit_prop = on_submit_prop.clone();
            let error = error.clone();
            let is_loading = is_loading.clone();
            let edit_id = edit_id.clone();

            spawn_local(async move {
                is_loading.set(true);
                error.set(None);
                let result = if let Some(id) = edit_id {
                    CertificateService::update(&id, name_val, desc_val).await
                } else {
                    CertificateService::create(name_val, desc_val)
                        .await
                        .map(|_| ())
                };
                match result {
                    Ok(_) => on_submit_prop.emit(()),
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
        })
    };

    html! {
        <form onsubmit={on_submit} class="bg-white shadow-sm rounded-lg p-6 border border-gray-100">
            <h3 class="text-base font-semibold text-gray-900 mb-4">
                {if is_edit { "자격증 정보 수정" } else { "새 자격증 추가" }}
            </h3>
            <div class="space-y-4">
                <div>
                    <label for="cert-name" class="block text-sm font-medium text-gray-700">
                        {"자격증 이름"}
                    </label>
                    <input
                        type="text"
                        id="cert-name"
                        value={(*name).clone()}
                        oninput={on_name_input}
                        class="mt-1 block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                        placeholder="예: 정보처리기사"
                        disabled={*is_loading}
                    />
                </div>

                <div>
                    <label for="cert-description" class="block text-sm font-medium text-gray-700">
                        {"설명"}
                    </label>
                    <input
                        type="text"
                        id="cert-description"
                        value={(*description).clone()}
                        oninput={on_desc_input}
                        class="mt-1 block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                        placeholder="자격증에 대한 간단한 설명"
                        disabled={*is_loading}
                    />
                </div>

                if let Some(err) = &*error {
                    <div class="text-red-600 text-sm">
                        {err}
                    </div>
                }

                <div class="flex justify-end space-x-3">
                    <button
                        type="button"
                        onclick={let on_cancel = props.on_cancel.clone(); move |_| on_cancel.emit(())}
                        class="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-md hover:bg-gray-50"
                        disabled={*is_loading}
                    >
                        {"취소"}
                    </button>
                    <button
                        type="submit"
                        class="px-4 py-2 text-sm font-medium text-white bg-blue-600 rounded-md hover:bg-blue-700 disabled:opacity-50"
                        disabled={*is_loading}
                    >
                        {if *is_loading { "저장 중..." } else if is_edit { "수정 저장" } else { "저장" }}
                    </button>
                </div>
            </div>
        </form>
    }
}
