use crate::components::{ConfirmModal, Markdown};
use crate::models::Question;
use crate::routes::Route;
use crate::services::QuestionService;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlSelectElement};
use yew::prelude::*;
use yew_router::prelude::*;

#[derive(Properties, PartialEq)]
pub struct QuestionListProps {
    pub certificate_id: String,
}

#[derive(Clone, Copy, PartialEq)]
enum SortOrder {
    Newest,
    LowestAccuracy,
    OldestAttempt,
}

const QUESTIONS_PER_PAGE: usize = 10;
const PAGES_PER_VIEW: usize = 10;

fn accuracy_badge(question: &Question) -> (&'static str, String) {
    if question.attempt_count == 0 {
        return ("bg-gray-100 text-gray-600", "미풀이".to_string());
    }
    let pct = (question.correct_count * 100) / question.attempt_count;
    let color = if pct >= 80 {
        "bg-green-100 text-green-800"
    } else if pct >= 50 {
        "bg-amber-100 text-amber-800"
    } else {
        "bg-red-100 text-red-800"
    };
    (
        color,
        format!(
            "정답률 {}% ({}/{})",
            pct, question.correct_count, question.attempt_count
        ),
    )
}

#[function_component(QuestionList)]
pub fn question_list(props: &QuestionListProps) -> Html {
    let questions = use_state(Vec::<Question>::new);
    let error = use_state(|| None::<String>);
    let is_loading = use_state(|| true);
    let current_page = use_state(|| 1usize);
    let search_term = use_state(String::new);
    let selected_tag = use_state(String::new);
    let only_bookmarked = use_state(|| false);
    let show_answers = use_state(|| true);
    let sort_order = use_state(|| SortOrder::Newest);
    let collapsed_ids = use_state(HashSet::<String>::new);
    let pending_delete = use_state(|| None::<String>);

    {
        let questions = questions.clone();
        let error = error.clone();
        let is_loading = is_loading.clone();
        let certificate_id = props.certificate_id.clone();
        use_effect_with(certificate_id, move |certificate_id| {
            let certificate_id = certificate_id.clone();
            spawn_local(async move {
                is_loading.set(true);
                error.set(None);
                match QuestionService::get_by_certificate(&certificate_id).await {
                    Ok(mut quests) => {
                        quests.sort_by_key(|a| Reverse(a.created_at));
                        questions.set(quests);
                    }
                    Err(e) => error.set(Some(e)),
                }
                is_loading.set(false);
            });
            || ()
        });
    }

    let all_tags: Vec<String> = {
        let mut set = BTreeSet::new();
        for q in questions.iter() {
            for tag in &q.tags {
                let trimmed = tag.trim();
                if !trimmed.is_empty() {
                    set.insert(trimmed.to_string());
                }
            }
        }
        set.into_iter().collect()
    };

    let on_confirm_delete = {
        let questions = questions.clone();
        let error = error.clone();
        let pending_delete = pending_delete.clone();
        Callback::from(move |_| {
            if let Some(id) = (*pending_delete).clone() {
                let questions = questions.clone();
                let error = error.clone();
                pending_delete.set(None);
                spawn_local(async move {
                    if let Err(e) = QuestionService::delete(&id).await {
                        error.set(Some(e));
                    } else {
                        questions.set(
                            questions
                                .iter()
                                .filter(|q| q.id != id)
                                .cloned()
                                .collect(),
                        );
                    }
                });
            }
        })
    };

    let on_toggle_bookmark = {
        let questions = questions.clone();
        let error = error.clone();
        Callback::from(move |(id, next_state): (String, bool)| {
            let mut updated = (*questions).clone();
            if let Some(q) = updated.iter_mut().find(|q| q.id == id) {
                q.is_bookmarked = next_state;
            }
            questions.set(updated);

            let questions = questions.clone();
            let error = error.clone();
            spawn_local(async move {
                if let Err(e) = QuestionService::set_bookmarked(&id, next_state).await {
                    error.set(Some(e));
                    let mut reverted = (*questions).clone();
                    if let Some(q) = reverted.iter_mut().find(|q| q.id == id) {
                        q.is_bookmarked = !next_state;
                    }
                    questions.set(reverted);
                }
            });
        })
    };

    let on_toggle_collapse = {
        let collapsed_ids = collapsed_ids.clone();
        Callback::from(move |id: String| {
            let mut next = (*collapsed_ids).clone();
            if !next.remove(&id) {
                next.insert(id);
            }
            collapsed_ids.set(next);
        })
    };

    let on_search = {
        let search_term = search_term.clone();
        let current_page = current_page.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            search_term.set(input.value());
            current_page.set(1);
        })
    };

    let on_tag_change = {
        let selected_tag = selected_tag.clone();
        let current_page = current_page.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e.target_dyn_into::<HtmlSelectElement>() {
                selected_tag.set(select.value());
                current_page.set(1);
            }
        })
    };

    let on_sort_change = {
        let sort_order = sort_order.clone();
        let current_page = current_page.clone();
        Callback::from(move |e: Event| {
            if let Some(select) = e.target_dyn_into::<HtmlSelectElement>() {
                let order = match select.value().as_str() {
                    "lowest" => SortOrder::LowestAccuracy,
                    "oldest" => SortOrder::OldestAttempt,
                    _ => SortOrder::Newest,
                };
                sort_order.set(order);
                current_page.set(1);
            }
        })
    };

    let term = search_term.to_lowercase();
    let mut filtered_questions: Vec<&Question> = questions
        .iter()
        .filter(|q| {
            if *only_bookmarked && !q.is_bookmarked {
                return false;
            }
            if !selected_tag.is_empty() && !q.tags.iter().any(|t| t == &*selected_tag) {
                return false;
            }
            if term.is_empty() {
                return true;
            }
            q.content.to_lowercase().contains(&term)
                || q.options
                    .iter()
                    .any(|opt| opt.content.to_lowercase().contains(&term))
                || q.tags.iter().any(|t| t.to_lowercase().contains(&term))
        })
        .collect();

    match *sort_order {
        SortOrder::Newest => {
            filtered_questions.sort_by_key(|q| Reverse(q.created_at));
        }
        SortOrder::LowestAccuracy => {
            filtered_questions.sort_by(|a, b| {
                let acc_a = if a.attempt_count == 0 {
                    101.0
                } else {
                    (a.correct_count as f64) * 100.0 / (a.attempt_count as f64)
                };
                let acc_b = if b.attempt_count == 0 {
                    101.0
                } else {
                    (b.correct_count as f64) * 100.0 / (b.attempt_count as f64)
                };
                acc_a
                    .partial_cmp(&acc_b)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| Reverse(a.attempt_count).cmp(&Reverse(b.attempt_count)))
            });
        }
        SortOrder::OldestAttempt => {
            filtered_questions.sort_by_key(|q| q.last_attempt);
        }
    }

    let total_items = filtered_questions.len();
    let total_pages = (total_items as f64 / QUESTIONS_PER_PAGE as f64).ceil() as usize;
    let safe_page = if total_pages == 0 {
        1
    } else {
        (*current_page).min(total_pages)
    };

    let current_page_group = (safe_page - 1) / PAGES_PER_VIEW;
    let start_page = current_page_group * PAGES_PER_VIEW + 1;
    let end_page = (start_page + PAGES_PER_VIEW - 1).min(total_pages);
    let start_index = (safe_page - 1) * QUESTIONS_PER_PAGE;
    let page_questions: Vec<&Question> = filtered_questions
        .into_iter()
        .skip(start_index)
        .take(QUESTIONS_PER_PAGE)
        .collect();

    let all_on_page_collapsed = !page_questions.is_empty()
        && page_questions
            .iter()
            .all(|q| collapsed_ids.contains(&q.id));

    let on_toggle_all_page = {
        let collapsed_ids = collapsed_ids.clone();
        let page_ids: Vec<String> = page_questions.iter().map(|q| q.id.clone()).collect();
        Callback::from(move |_| {
            let mut next = (*collapsed_ids).clone();
            if all_on_page_collapsed {
                for id in &page_ids {
                    next.remove(id);
                }
            } else {
                for id in &page_ids {
                    next.insert(id.clone());
                }
            }
            collapsed_ids.set(next);
        })
    };

    html! {
        <div class="space-y-4">
            <ConfirmModal
                open={pending_delete.is_some()}
                title="문제 삭제"
                message="정말로 이 문제를 삭제하시겠습니까?"
                confirm_label="삭제"
                on_confirm={on_confirm_delete}
                on_cancel={let pending_delete = pending_delete.clone(); Callback::from(move |_| pending_delete.set(None))}
            />

            // 헤더 및 검색/필터/토글 바
            <div class="flex flex-col gap-3">
                <div class="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-2">
                    <h3 class="text-lg font-medium text-gray-900">
                        {format!("문제 목록 ({}개)", total_items)}
                    </h3>
                    <div class="relative rounded-md shadow-sm sm:w-64">
                        <input
                            type="text"
                            class="block w-full rounded-md border-gray-300 pl-3 pr-3 focus:border-blue-500 focus:ring-blue-500 sm:text-sm p-2 border"
                            placeholder="문제/보기/태그 검색..."
                            value={(*search_term).clone()}
                            oninput={on_search}
                        />
                    </div>
                </div>

                <div class="flex flex-wrap items-center gap-2">
                    <select
                        onchange={on_sort_change}
                        class="rounded-md border-gray-300 text-xs sm:text-sm py-1.5 pl-2.5 pr-8 border bg-white text-gray-700"
                    >
                        <option value="newest" selected={*sort_order == SortOrder::Newest}>{"최신순"}</option>
                        <option value="lowest" selected={*sort_order == SortOrder::LowestAccuracy}>{"정답률 낮은 순"}</option>
                        <option value="oldest" selected={*sort_order == SortOrder::OldestAttempt}>{"오래 안 푼 순"}</option>
                    </select>

                    if !all_tags.is_empty() {
                        <select
                            onchange={on_tag_change}
                            class="rounded-md border-gray-300 text-xs sm:text-sm py-1.5 pl-2.5 pr-8 border bg-white text-gray-700"
                        >
                            <option value="" selected={selected_tag.is_empty()}>{"모든 태그"}</option>
                            {for all_tags.iter().map(|tag| {
                                html! {
                                    <option value={tag.clone()} selected={*selected_tag == *tag}>{format!("#{}", tag)}</option>
                                }
                            })}
                        </select>
                    }

                    <button
                        type="button"
                        onclick={{
                            let only_bookmarked = only_bookmarked.clone();
                            let current_page = current_page.clone();
                            move |_| {
                                only_bookmarked.set(!*only_bookmarked);
                                current_page.set(1);
                            }
                        }}
                        class={if *only_bookmarked {
                            "px-3 py-1.5 rounded-md text-xs sm:text-sm font-medium bg-amber-100 text-amber-800 border border-amber-300"
                        } else {
                            "px-3 py-1.5 rounded-md text-xs sm:text-sm font-medium bg-white text-gray-600 border border-gray-300 hover:bg-gray-50"
                        }}
                    >
                        {if *only_bookmarked { "★ 북마크만" } else { "☆ 북마크만" }}
                    </button>

                    <button
                        type="button"
                        onclick={let show_answers = show_answers.clone(); move |_| show_answers.set(!*show_answers)}
                        class={if *show_answers {
                            "px-3 py-1.5 rounded-md text-xs sm:text-sm font-medium bg-white text-gray-700 border border-gray-300 hover:bg-gray-50"
                        } else {
                            "px-3 py-1.5 rounded-md text-xs sm:text-sm font-medium bg-indigo-50 text-indigo-700 border border-indigo-300"
                        }}
                    >
                        {if *show_answers { "정답/해설 가리기" } else { "정답/해설 보기" }}
                    </button>

                    if !page_questions.is_empty() {
                        <button
                            type="button"
                            onclick={on_toggle_all_page}
                            class="px-3 py-1.5 rounded-md text-xs sm:text-sm font-medium bg-white text-gray-600 border border-gray-300 hover:bg-gray-50"
                        >
                            {if all_on_page_collapsed { "모두 펼치기" } else { "모두 접기" }}
                        </button>
                    }
                </div>
            </div>

            {if *is_loading {
                html! { <div class="text-center py-8 text-gray-500">{"문제를 불러오는 중..."}</div> }
            } else if let Some(err) = &*error {
                html! { <div class="text-red-600 text-center py-8">{format!("오류: {}", err)}</div> }
            } else if total_items == 0 {
                html! {
                    <div class="text-center py-8 text-gray-500">
                        {if search_term.is_empty() && selected_tag.is_empty() && !*only_bookmarked {
                            "등록된 문제가 없습니다."
                        } else {
                            "조건에 맞는 문제가 없습니다."
                        }}
                    </div>
                }
            } else {
                html! {
                    <>
                        <div class="space-y-3">
                            {for page_questions.iter().map(|question| {
                                let q_id = question.id.clone();
                                let q_id_bm = question.id.clone();
                                let q_id_col = question.id.clone();
                                let is_bookmarked = question.is_bookmarked;
                                let is_collapsed = collapsed_ids.contains(&question.id);
                                let on_toggle_bookmark = on_toggle_bookmark.clone();
                                let on_toggle_collapse = on_toggle_collapse.clone();
                                let pending_delete = pending_delete.clone();
                                let (badge_class, badge_text) = accuracy_badge(question);

                                html! {
                                    <div key={question.id.clone()} class="bg-gray-50 border border-gray-200 rounded-lg p-4">
                                        <div class="flex flex-wrap items-center justify-between gap-2 mb-2">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <button
                                                    type="button"
                                                    onclick={move |_| on_toggle_bookmark.emit((q_id_bm.clone(), !is_bookmarked))}
                                                    class={if is_bookmarked {
                                                        "text-amber-500 text-lg leading-none"
                                                    } else {
                                                        "text-gray-300 hover:text-amber-400 text-lg leading-none"
                                                    }}
                                                    title={if is_bookmarked { "북마크 해제" } else { "북마크 추가" }}
                                                >
                                                    {if is_bookmarked { "★" } else { "☆" }}
                                                </button>
                                                <span class={format!("inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium {}", badge_class)}>
                                                    {badge_text}
                                                </span>
                                                {for question.tags.iter().map(|tag| {
                                                    let tag_val = tag.clone();
                                                    let selected_tag = selected_tag.clone();
                                                    let current_page = current_page.clone();
                                                    html! {
                                                        <button
                                                            type="button"
                                                            onclick={move |_| {
                                                                selected_tag.set(tag_val.clone());
                                                                current_page.set(1);
                                                            }}
                                                            class="inline-flex items-center px-2 py-0.5 rounded bg-blue-50 text-blue-700 text-xs hover:bg-blue-100"
                                                        >
                                                            {format!("#{}", tag)}
                                                        </button>
                                                    }
                                                })}
                                            </div>
                                            <div class="flex items-center space-x-3 text-sm">
                                                <button
                                                    type="button"
                                                    onclick={move |_| on_toggle_collapse.emit(q_id_col.clone())}
                                                    class="text-gray-500 hover:text-gray-800"
                                                >
                                                    {if is_collapsed { "펼치기" } else { "접기" }}
                                                </button>
                                                <Link<Route> to={Route::EditQuestion { id: question.id.clone() }}>
                                                    <span class="text-blue-600 hover:text-blue-900">{"수정"}</span>
                                                </Link<Route>>
                                                <button
                                                    type="button"
                                                    onclick={move |_| pending_delete.set(Some(q_id.clone()))}
                                                    class="text-red-600 hover:text-red-900"
                                                >
                                                    {"삭제"}
                                                </button>
                                            </div>
                                        </div>

                                        <div class={if is_collapsed { "line-clamp-2 overflow-hidden" } else { "" }}>
                                            <Markdown content={question.content.clone()} />
                                        </div>

                                        if !is_collapsed {
                                            <div class="mt-3 space-y-1.5">
                                                {for question.options.iter().enumerate().map(|(opt_idx, option)| {
                                                    let highlight = *show_answers && option.is_correct;
                                                    html! {
                                                        <div class={if highlight {
                                                            "flex items-start gap-2 p-2 rounded bg-green-50 border border-green-200 text-green-900"
                                                        } else {
                                                            "flex items-start gap-2 p-2 rounded bg-white border border-gray-100 text-gray-700"
                                                        }}>
                                                            <span class="font-medium text-sm pt-0.5 shrink-0">{format!("{}.", opt_idx + 1)}</span>
                                                            <div class="flex-1 min-w-0">
                                                                <Markdown content={option.content.clone()} />
                                                                if *show_answers && !option.explanation.is_empty() {
                                                                    <div class="mt-1 text-xs text-gray-600 bg-gray-50 p-1.5 rounded border border-gray-100">
                                                                        <Markdown content={option.explanation.clone()} />
                                                                    </div>
                                                                }
                                                            </div>
                                                            if highlight {
                                                                <span class="text-green-600 font-bold shrink-0">{"✓"}</span>
                                                            }
                                                        </div>
                                                    }
                                                })}
                                            </div>

                                            if *show_answers && !question.explanation.is_empty() {
                                                <div class="mt-3 p-3 bg-white rounded border border-gray-200">
                                                    <p class="text-xs font-semibold text-gray-500 mb-1">{"전체 해설"}</p>
                                                    <Markdown content={question.explanation.clone()} />
                                                </div>
                                            }
                                        }
                                    </div>
                                }
                            })}
                        </div>

                        if total_pages > 1 {
                            <div class="flex justify-center mt-6 flex-wrap gap-2">
                                <button
                                    onclick={{
                                        let current_page = current_page.clone();
                                        move |_| current_page.set(safe_page.saturating_sub(1).max(1))
                                    }}
                                    disabled={safe_page == 1}
                                    class="px-3 py-1 rounded-md border border-gray-300 bg-white text-gray-600 hover:bg-gray-100 disabled:opacity-50"
                                >
                                    {"이전"}
                                </button>

                                {for (start_page..=end_page).map(|page| {
                                    let current_page = current_page.clone();
                                    html! {
                                        <button
                                            key={page}
                                            onclick={move |_| current_page.set(page)}
                                            class={if safe_page == page {
                                                "px-3 py-1 rounded-md border border-blue-500 bg-blue-500 text-white"
                                            } else {
                                                "px-3 py-1 rounded-md border border-gray-300 bg-white text-gray-600 hover:bg-gray-100"
                                            }}
                                        >
                                            {page}
                                        </button>
                                    }
                                })}

                                <button
                                    onclick={{
                                        let current_page = current_page.clone();
                                        move |_| current_page.set((safe_page + 1).min(total_pages))
                                    }}
                                    disabled={safe_page == total_pages}
                                    class="px-3 py-1 rounded-md border border-gray-300 bg-white text-gray-600 hover:bg-gray-100 disabled:opacity-50"
                                >
                                    {"다음"}
                                </button>
                            </div>
                        }
                    </>
                }
            }}
        </div>
    }
}
