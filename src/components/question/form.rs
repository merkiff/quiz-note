use crate::components::Markdown;
use crate::models::{Certificate, Question, QuestionOption};
use crate::routes::Route;
use crate::services::{CertificateService, QuestionService};
use std::collections::HashSet;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};
use yew::prelude::*;
use yew_router::prelude::*;

#[derive(Properties, PartialEq)]
pub struct QuestionFormProps {
    #[prop_or_default]
    pub id: Option<String>,
    #[prop_or_default]
    pub certificate_id: Option<String>,
}

fn default_options() -> Vec<(String, bool, String)> {
    vec![
        (String::new(), false, String::new()),
        (String::new(), false, String::new()),
        (String::new(), false, String::new()),
        (String::new(), false, String::new()),
    ]
}

fn parse_tags(input: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for part in input.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            result.push(trimmed.to_string());
        }
    }
    result
}

#[function_component(QuestionForm)]
pub fn question_form(props: &QuestionFormProps) -> Html {
    let navigator = use_navigator();
    let question_id = props.id.clone();
    let preset_cert_id = props.certificate_id.clone();
    let is_edit_mode = question_id.is_some();

    let loaded_question = use_state(|| None::<Question>);
    let certificates = use_state(Vec::<Certificate>::new);
    let selected_certificate = use_state(String::new);
    let question_content = use_state(String::new);
    let explanation = use_state(String::new);
    let tags_input = use_state(String::new);
    let is_bookmarked = use_state(|| false);
    let allow_multiple = use_state(|| false);
    let options = use_state(default_options);
    let error = use_state(|| None::<String>);
    let success_msg = use_state(|| None::<String>);
    let is_loading = use_state(|| true);

    {
        let loaded_question = loaded_question.clone();
        let certificates = certificates.clone();
        let error = error.clone();
        let success_msg = success_msg.clone();
        let is_loading = is_loading.clone();
        let question_content = question_content.clone();
        let explanation = explanation.clone();
        let tags_input = tags_input.clone();
        let is_bookmarked = is_bookmarked.clone();
        let allow_multiple = allow_multiple.clone();
        let options = options.clone();
        let selected_certificate = selected_certificate.clone();

        use_effect_with(
            (question_id.clone(), preset_cert_id.clone()),
            move |(question_id, preset_cert_id)| {
                let question_id = question_id.clone();
                let preset_cert_id = preset_cert_id.clone();
                spawn_local(async move {
                    is_loading.set(true);
                    error.set(None);
                    success_msg.set(None);
                    match CertificateService::get_all().await {
                        Ok(certs) => certificates.set(certs),
                        Err(e) => error.set(Some(e)),
                    }

                    if let Some(id) = question_id {
                        match QuestionService::get_by_id(&id).await {
                            Ok(q) => {
                                let correct_count = q.options.iter().filter(|o| o.is_correct).count();
                                selected_certificate.set(q.certificate_id.clone());
                                question_content.set(q.content.clone());
                                explanation.set(q.explanation.clone());
                                tags_input.set(q.tags.join(", "));
                                is_bookmarked.set(q.is_bookmarked);
                                allow_multiple.set(correct_count > 1);
                                let opts = q
                                    .options
                                    .iter()
                                    .map(|o| (o.content.clone(), o.is_correct, o.explanation.clone()))
                                    .collect();
                                options.set(opts);
                                loaded_question.set(Some(q));
                            }
                            Err(e) => error.set(Some(e)),
                        }
                    } else {
                        loaded_question.set(None);
                        selected_certificate.set(preset_cert_id.unwrap_or_default());
                        question_content.set(String::new());
                        explanation.set(String::new());
                        tags_input.set(String::new());
                        is_bookmarked.set(false);
                        allow_multiple.set(false);
                        options.set(default_options());
                    }
                    is_loading.set(false);
                });
                || ()
            },
        );
    }

    let on_certificate_change = {
        let selected_certificate = selected_certificate.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e.target_dyn_into::<HtmlSelectElement>() {
                selected_certificate.set(select.value());
            }
        })
    };

    let on_question_change = {
        let question_content = question_content.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlTextAreaElement = e.target_unchecked_into();
            question_content.set(target.value());
        })
    };

    let on_explanation_change = {
        let explanation = explanation.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlTextAreaElement = e.target_unchecked_into();
            explanation.set(target.value());
        })
    };

    let on_tags_input = {
        let tags_input = tags_input.clone();
        Callback::from(move |e: InputEvent| {
            let target: HtmlInputElement = e.target_unchecked_into();
            tags_input.set(target.value());
        })
    };

    let on_option_change = {
        let options = options.clone();
        Callback::from(move |(idx, value): (usize, String)| {
            let mut opts = (*options).clone();
            if let Some(opt) = opts.get_mut(idx) {
                opt.0 = value;
            }
            options.set(opts);
        })
    };

    let on_correct_change = {
        let options = options.clone();
        let allow_multiple = allow_multiple.clone();
        Callback::from(move |idx: usize| {
            let mut opts = (*options).clone();
            if *allow_multiple {
                if let Some(opt) = opts.get_mut(idx) {
                    opt.1 = !opt.1;
                }
            } else {
                for (i, opt) in opts.iter_mut().enumerate() {
                    opt.1 = i == idx;
                }
            }
            options.set(opts);
        })
    };

    let on_toggle_multiple = {
        let allow_multiple = allow_multiple.clone();
        let options = options.clone();
        Callback::from(move |_| {
            let next = !*allow_multiple;
            if !next {
                let mut opts = (*options).clone();
                let mut kept = false;
                for opt in &mut opts {
                    if opt.1 {
                        if kept {
                            opt.1 = false;
                        } else {
                            kept = true;
                        }
                    }
                }
                options.set(opts);
            }
            allow_multiple.set(next);
        })
    };

    let on_option_explanation_change = {
        let options = options.clone();
        Callback::from(move |(idx, value): (usize, String)| {
            let mut opts = (*options).clone();
            if let Some(opt) = opts.get_mut(idx) {
                opt.2 = value;
            }
            options.set(opts);
        })
    };

    let add_option = {
        let options = options.clone();
        Callback::from(move |_| {
            let mut opts = (*options).clone();
            opts.push((String::new(), false, String::new()));
            options.set(opts);
        })
    };

    let remove_option = {
        let options = options.clone();
        Callback::from(move |idx: usize| {
            let mut opts = (*options).clone();
            if opts.len() > 2 {
                opts.remove(idx);
                options.set(opts);
            }
        })
    };

    let do_save = {
        let navigator = navigator.clone();
        let selected_certificate = selected_certificate.clone();
        let question_content = question_content.clone();
        let explanation = explanation.clone();
        let tags_input = tags_input.clone();
        let is_bookmarked = is_bookmarked.clone();
        let options = options.clone();
        let loaded_question = loaded_question.clone();
        let error = error.clone();
        let success_msg = success_msg.clone();
        let is_loading = is_loading.clone();
        let question_id = props.id.clone();

        Callback::from(move |keep_adding: bool| {
            error.set(None);
            success_msg.set(None);

            if selected_certificate.is_empty() {
                error.set(Some("자격증을 선택해주세요.".to_string()));
                return;
            }
            if question_content.trim().is_empty() {
                error.set(Some("문제를 입력해주세요.".to_string()));
                return;
            }
            if options.iter().filter(|(c, _, _)| !c.trim().is_empty()).count() < 2 {
                error.set(Some("최소 2개 이상의 보기를 입력해주세요.".to_string()));
                return;
            }
            if !options
                .iter()
                .any(|(c, correct, _)| !c.trim().is_empty() && *correct)
            {
                error.set(Some("정답을 최소 1개 선택해주세요.".to_string()));
                return;
            }

            let navigator = navigator.clone();
            let error = error.clone();
            let success_msg = success_msg.clone();
            let is_loading = is_loading.clone();
            let question_id = question_id.clone();
            let selected_certificate_val = (*selected_certificate).clone();
            let question_content_handle = question_content.clone();
            let explanation_handle = explanation.clone();
            let tags_input_handle = tags_input.clone();
            let is_bookmarked_handle = is_bookmarked.clone();
            let options_handle = options.clone();
            let loaded_question = loaded_question.clone();

            spawn_local(async move {
                is_loading.set(true);

                let opts_to_save: Vec<QuestionOption> = (*options_handle)
                    .iter()
                    .filter(|(c, _, _)| !c.trim().is_empty())
                    .map(|(content, is_correct, expl)| {
                        let mut opt = QuestionOption::new(content.clone(), *is_correct);
                        opt.explanation = expl.clone();
                        opt
                    })
                    .collect();
                let tags = parse_tags(&tags_input_handle);
                let bookmarked = *is_bookmarked_handle;

                let result = if let Some(id) = question_id {
                    let base = if let Some(q) = (*loaded_question).clone() {
                        Ok(q)
                    } else {
                        QuestionService::get_by_id(&id).await
                    };
                    match base {
                        Ok(mut question) => {
                            question.content = (*question_content_handle).clone();
                            question.explanation = (*explanation_handle).clone();
                            question.tags = tags;
                            question.is_bookmarked = bookmarked;
                            question.options = opts_to_save;
                            QuestionService::update(question).await.map(|_| ())
                        }
                        Err(e) => Err(e),
                    }
                } else {
                    let mut question = Question::new(
                        selected_certificate_val.clone(),
                        (*question_content_handle).clone(),
                    );
                    question.explanation = (*explanation_handle).clone();
                    question.tags = tags;
                    question.is_bookmarked = bookmarked;
                    question.options = opts_to_save;
                    QuestionService::create(question).await.map(|_| ())
                };

                match result {
                    Ok(_) => {
                        if keep_adding {
                            question_content_handle.set(String::new());
                            explanation_handle.set(String::new());
                            tags_input_handle.set(String::new());
                            is_bookmarked_handle.set(false);
                            options_handle.set(default_options());
                            success_msg.set(Some(
                                "저장되었습니다! 이어서 다음 문제를 작성하세요.".to_string(),
                            ));
                        } else if let Some(nav) = navigator {
                            nav.push(&Route::CertificateDetail {
                                id: selected_certificate_val,
                            });
                        }
                    }
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
        })
    };

    let on_submit = {
        let do_save = do_save.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            do_save.emit(false);
        })
    };

    let parsed_tags = parse_tags(&tags_input);

    html! {
        <div class="max-w-4xl mx-auto px-4 py-5 sm:p-6">
            <h2 class="text-2xl font-bold text-gray-900 mb-6">
                {if is_edit_mode { "문제 수정" } else { "새 문제 작성" }}
            </h2>

            if let Some(msg) = &*success_msg {
                <div class="mb-4 p-3 rounded-md bg-green-50 border border-green-200 text-sm text-green-800">
                    {msg}
                </div>
            }

            <form onsubmit={on_submit} class="space-y-6">
                <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                    <div>
                        <label for="certificate-select" class="block text-sm font-medium text-gray-700">{"자격증 선택"}</label>
                        <select
                            id="certificate-select"
                            class="mt-1 block w-full pl-3 pr-10 py-2 text-base border-gray-300 focus:outline-none focus:ring-blue-500 focus:border-blue-500 sm:text-sm rounded-md border"
                            onchange={on_certificate_change}
                            disabled={*is_loading || is_edit_mode}
                        >
                            <option value="" selected={selected_certificate.is_empty()}>{"자격증을 선택하세요"}</option>
                            {for certificates.iter().map(|cert| {
                                html! { <option value={cert.id.clone()} selected={*selected_certificate == cert.id}>{&cert.name}</option> }
                            })}
                        </select>
                    </div>

                    <div>
                        <label for="tags-input" class="block text-sm font-medium text-gray-700">
                            {"태그 (쉼표로 구분)"}
                        </label>
                        <input
                            id="tags-input"
                            type="text"
                            value={(*tags_input).clone()}
                            oninput={on_tags_input}
                            placeholder="예: SQL, 네트워크, 1과목"
                            class="mt-1 block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                            disabled={*is_loading}
                        />
                        if !parsed_tags.is_empty() {
                            <div class="flex flex-wrap gap-1 mt-1.5">
                                {for parsed_tags.iter().map(|tag| {
                                    html! {
                                        <span class="inline-flex items-center px-2 py-0.5 rounded bg-blue-50 text-blue-700 text-xs">
                                            {format!("#{}", tag)}
                                        </span>
                                    }
                                })}
                            </div>
                        }
                    </div>
                </div>

                <div class="flex flex-wrap items-center gap-6">
                    <label class="inline-flex items-center gap-2 text-sm text-gray-700 cursor-pointer">
                        <input
                            type="checkbox"
                            checked={*is_bookmarked}
                            onchange={let is_bookmarked = is_bookmarked.clone(); move |_| is_bookmarked.set(!*is_bookmarked)}
                            class="rounded border-gray-300 text-amber-500 focus:ring-amber-500"
                            disabled={*is_loading}
                        />
                        {"★ 북마크(중요/헷갈림) 표시"}
                    </label>
                    <label class="inline-flex items-center gap-2 text-sm text-gray-700 cursor-pointer">
                        <input
                            type="checkbox"
                            checked={*allow_multiple}
                            onchange={on_toggle_multiple}
                            class="rounded border-gray-300 text-blue-600 focus:ring-blue-500"
                            disabled={*is_loading}
                        />
                        {"복수 정답 허용"}
                    </label>
                </div>

                <div>
                    <label class="block text-sm font-medium text-gray-700 mb-2">
                        {"문제 (마크다운 및 코드 블록 지원)"}
                    </label>
                    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                        <textarea
                            value={(*question_content).clone()}
                            oninput={on_question_change}
                            rows="6"
                            class="block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border font-mono"
                            placeholder="문제를 입력하세요. (예: **굵게**, ```sql ... ```)"
                            disabled={*is_loading}
                        />
                        <div class="border rounded-md p-3 bg-gray-50 overflow-y-auto h-full min-h-[150px]">
                            <p class="text-xs text-gray-400 mb-2 font-bold">{"미리보기"}</p>
                            <Markdown content={(*question_content).clone()} />
                        </div>
                    </div>
                </div>

                <div>
                    <div class="flex justify-between items-center mb-2">
                        <label class="block text-sm font-medium text-gray-700">
                            {if *allow_multiple { "보기 (정답 모두 체크)" } else { "보기 (정답 선택)" }}
                        </label>
                        <button
                            type="button"
                            onclick={add_option}
                            class="text-sm text-blue-600 hover:text-blue-900"
                            disabled={*is_loading}
                        >
                            {"+ 보기 추가"}
                        </button>
                    </div>

                    <div class="space-y-4">
                        {for options.iter().enumerate().map(|(idx, (content, is_correct, expl))| {
                            let on_option_change = on_option_change.clone();
                            let on_correct_change = on_correct_change.clone();
                            let on_option_explanation_change = on_option_explanation_change.clone();
                            let remove_option = remove_option.clone();
                            let content_value = content.clone();
                            let expl_value = expl.clone();

                            html! {
                                <div key={idx.to_string()} class={if *is_correct {
                                    "p-4 border border-green-300 rounded-lg bg-green-50/40 shadow-sm"
                                } else {
                                    "p-4 border rounded-lg bg-white shadow-sm"
                                }}>
                                    <div class="flex items-start space-x-3">
                                        <div class="pt-2">
                                            <input
                                                type={if *allow_multiple { "checkbox" } else { "radio" }}
                                                name="correct_answer"
                                                checked={*is_correct}
                                                onchange={move |_| on_correct_change.emit(idx)}
                                                class={if *allow_multiple {
                                                    "h-4 w-4 rounded text-blue-600 border-gray-300 focus:ring-blue-500"
                                                } else {
                                                    "h-4 w-4 text-blue-600 border-gray-300 focus:ring-blue-500"
                                                }}
                                                disabled={*is_loading}
                                            />
                                        </div>
                                        <div class="flex-1 space-y-3">
                                            <div>
                                                <input
                                                    type="text"
                                                    value={content_value.clone()}
                                                    oninput={move |e: InputEvent| {
                                                        let target: HtmlInputElement = e.target_unchecked_into();
                                                        on_option_change.emit((idx, target.value()));
                                                    }}
                                                    placeholder={format!("보기 {}", idx + 1)}
                                                    class="block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                                                    disabled={*is_loading}
                                                />
                                                if !content_value.is_empty() {
                                                    <div class="mt-1 p-2 bg-gray-50 rounded border border-gray-100">
                                                        <p class="text-[10px] text-gray-400 mb-1">{"미리보기"}</p>
                                                        <Markdown content={content_value.clone()} />
                                                    </div>
                                                }
                                            </div>
                                            <div>
                                                <textarea
                                                    value={expl_value.clone()}
                                                    oninput={move |e: InputEvent| {
                                                        let target: HtmlTextAreaElement = e.target_unchecked_into();
                                                        on_option_explanation_change.emit((idx, target.value()));
                                                    }}
                                                    placeholder="이 보기에 대한 해설 (선택사항)"
                                                    rows="2"
                                                    class="block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                                                    disabled={*is_loading}
                                                />
                                                if !expl_value.is_empty() {
                                                    <div class="mt-1 p-2 bg-gray-50 rounded border border-gray-100">
                                                        <p class="text-[10px] text-gray-400 mb-1">{"해설 미리보기"}</p>
                                                        <Markdown content={expl_value.clone()} />
                                                    </div>
                                                }
                                            </div>
                                        </div>
                                        if options.len() > 2 {
                                            <button
                                                type="button"
                                                onclick={move |_| remove_option.emit(idx)}
                                                class="text-red-600 hover:text-red-900 disabled:opacity-50 p-1 text-sm"
                                                disabled={*is_loading}
                                            >
                                                {"삭제"}
                                            </button>
                                        }
                                    </div>
                                </div>
                            }
                        })}
                    </div>
                </div>

                <div>
                    <label class="block text-sm font-medium text-gray-700 mb-2">
                        {"전체 해설 (선택사항)"}
                    </label>
                    <div class="space-y-2">
                        <textarea
                            value={(*explanation).clone()}
                            oninput={on_explanation_change}
                            rows="3"
                            class="block w-full rounded-md border-gray-300 shadow-sm focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                            placeholder="문제에 대한 전체 해설을 입력하세요"
                            disabled={*is_loading}
                        />
                        if !explanation.is_empty() {
                            <div class="border rounded-md p-3 bg-gray-50">
                                <p class="text-xs text-gray-400 mb-2 font-bold">{"해설 미리보기"}</p>
                                <Markdown content={(*explanation).clone()} />
                            </div>
                        }
                    </div>
                </div>

                if let Some(err) = &*error {
                    <div class="text-red-600 text-sm">{err}</div>
                }

                <div class="flex flex-wrap justify-end gap-3">
                    <Link<Route> to={if !selected_certificate.is_empty() {
                        Route::CertificateDetail { id: (*selected_certificate).clone() }
                    } else {
                        Route::Certificates
                    }}>
                        <button type="button" class="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-md hover:bg-gray-50">
                            {"취소"}
                        </button>
                    </Link<Route>>
                    if !is_edit_mode {
                        <button
                            type="button"
                            onclick={let do_save = do_save.clone(); move |_| do_save.emit(true)}
                            class="px-4 py-2 text-sm font-medium text-blue-700 bg-blue-50 border border-blue-200 rounded-md hover:bg-blue-100 disabled:opacity-50"
                            disabled={*is_loading}
                        >
                            {"저장 후 계속 추가"}
                        </button>
                    }
                    <button
                        type="submit"
                        class="px-4 py-2 text-sm font-medium text-white bg-blue-600 rounded-md hover:bg-blue-700 disabled:opacity-50"
                        disabled={*is_loading}
                    >
                        {if *is_loading { "저장 중..." } else { "문제 저장" }}
                    </button>
                </div>
            </form>
        </div>
    }
}
