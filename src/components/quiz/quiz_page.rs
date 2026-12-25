use crate::components::Markdown;
use crate::models::{Certificate, Question, QuestionOption};
use crate::routes::Route;
use crate::services::{CertificateService, QuestionService};
use gloo::events::EventListener;
use gloo::storage::{SessionStorage, Storage};
use rand::seq::SliceRandom;
use rand::thread_rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{window, HtmlSelectElement, KeyboardEvent};
use yew::prelude::*;
use yew_router::prelude::*;

#[derive(Properties, PartialEq)]
pub struct QuizPageProps {
    pub certificate_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum QuizMode {
    All,
    Unattempted,
    Weak,
    Bookmarked,
    OldestReview,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct QuizConfig {
    mode: QuizMode,
    tag: String,
    limit: Option<usize>,
    shuffle_questions: bool,
    shuffle_options: bool,
}

impl Default for QuizConfig {
    fn default() -> Self {
        Self {
            mode: QuizMode::All,
            tag: String::new(),
            limit: None,
            shuffle_questions: true,
            shuffle_options: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct QuizItem {
    question_id: String,
    option_order: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedQuizSession {
    items: Vec<QuizItem>,
    current_index: usize,
    solved_ids: HashSet<String>,
    wrong_ids: HashSet<String>,
    stats_recorded_ids: HashSet<String>,
    correct_first_try: usize,
    config: QuizConfig,
}

#[derive(Clone, PartialEq)]
enum QuizPhase {
    Loading,
    NoQuestions,
    Setup,
    InProgress,
    Completed,
}

fn session_key(cert_id: &str) -> String {
    format!("quiz_note_quiz_session_{}", cert_id)
}

fn filter_questions_for_config<'a>(all: &'a [Question], config: &QuizConfig) -> Vec<&'a Question> {
    let mut list: Vec<&Question> = all
        .iter()
        .filter(|q| {
            if !config.tag.is_empty() && !q.tags.iter().any(|t| t == &config.tag) {
                return false;
            }
            match config.mode {
                QuizMode::All | QuizMode::OldestReview => true,
                QuizMode::Unattempted => q.attempt_count == 0,
                QuizMode::Weak => {
                    q.attempt_count > 0 && (q.correct_count * 100) < (q.attempt_count * 60)
                }
                QuizMode::Bookmarked => q.is_bookmarked,
            }
        })
        .collect();

    if config.mode == QuizMode::OldestReview {
        list.sort_by_key(|q| q.last_attempt);
    }

    list
}

fn build_items(selected: &[&Question], config: &QuizConfig) -> Vec<QuizItem> {
    let mut rng = thread_rng();
    let mut ordered: Vec<&Question> = selected.to_vec();
    if config.shuffle_questions && config.mode != QuizMode::OldestReview {
        ordered.shuffle(&mut rng);
    }
    if let Some(limit) = config.limit {
        ordered.truncate(limit);
    }

    ordered
        .into_iter()
        .map(|q| {
            let mut opt_ids: Vec<String> = q.options.iter().map(|o| o.id.clone()).collect();
            if config.shuffle_options {
                opt_ids.shuffle(&mut rng);
            }
            QuizItem {
                question_id: q.id.clone(),
                option_order: opt_ids,
            }
        })
        .collect()
}

fn ordered_options<'a>(question: &'a Question, option_order: &[String]) -> Vec<&'a QuestionOption> {
    let map: HashMap<&str, &QuestionOption> =
        question.options.iter().map(|o| (o.id.as_str(), o)).collect();
    let mut result = Vec::with_capacity(question.options.len());
    for id in option_order {
        if let Some(opt) = map.get(id.as_str()) {
            result.push(*opt);
        }
    }
    if result.len() < question.options.len() {
        let seen: HashSet<&str> = result.iter().map(|o| o.id.as_str()).collect();
        for opt in &question.options {
            if !seen.contains(opt.id.as_str()) {
                result.push(opt);
            }
        }
    }
    result
}

#[function_component(QuizPage)]
pub fn quiz_page(props: &QuizPageProps) -> Html {
    let certificate = use_state(|| None::<Certificate>);
    let all_questions = use_state(Vec::<Question>::new);
    let phase = use_state(|| QuizPhase::Loading);
    let config = use_state(QuizConfig::default);
    let session = use_state(|| None::<SavedQuizSession>);
    let saved_available = use_state(|| None::<SavedQuizSession>);

    // 현재 문제 전용 임시 UI 상태
    let tried_incorrect = use_state(HashSet::<String>::new);
    let multi_selected = use_state(HashSet::<String>::new);
    let multi_feedback = use_state(|| None::<String>);
    let error = use_state(|| None::<String>);

    let cert_id = props.certificate_id.clone();

    // 초기 데이터 로드 & 저장된 세션 탐지
    {
        let certificate = certificate.clone();
        let all_questions = all_questions.clone();
        let phase = phase.clone();
        let saved_available = saved_available.clone();
        let error = error.clone();
        let cert_id = cert_id.clone();

        use_effect_with(cert_id, move |cert_id| {
            let cert_id = cert_id.clone();
            phase.set(QuizPhase::Loading);
            error.set(None);

            spawn_local(async move {
                if let Ok(cert) = CertificateService::get_by_id(&cert_id).await {
                    certificate.set(Some(cert));
                }

                match QuestionService::get_by_certificate(&cert_id).await {
                    Ok(quests) if !quests.is_empty() => {
                        let key = session_key(&cert_id);
                        if let Ok(saved) = SessionStorage::get::<SavedQuizSession>(&key) {
                            let valid_ids: HashSet<&str> =
                                quests.iter().map(|q| q.id.as_str()).collect();
                            let still_valid = !saved.items.is_empty()
                                && saved
                                    .items
                                    .iter()
                                    .all(|item| valid_ids.contains(item.question_id.as_str()));
                            if still_valid {
                                saved_available.set(Some(saved));
                            } else {
                                SessionStorage::delete(&key);
                                saved_available.set(None);
                            }
                        } else {
                            saved_available.set(None);
                        }
                        all_questions.set(quests);
                        phase.set(QuizPhase::Setup);
                    }
                    Ok(_) => phase.set(QuizPhase::NoQuestions),
                    Err(e) => {
                        error.set(Some(e));
                        phase.set(QuizPhase::NoQuestions);
                    }
                }
            });
            || ()
        });
    }

    let persist_session = {
        let cert_id = cert_id.clone();
        Callback::from(move |maybe: Option<SavedQuizSession>| {
            let key = session_key(&cert_id);
            if let Some(s) = maybe {
                let _ = SessionStorage::set(&key, s);
            } else {
                SessionStorage::delete(&key);
            }
        })
    };

    let start_with_items = {
        let session = session.clone();
        let saved_available = saved_available.clone();
        let phase = phase.clone();
        let tried_incorrect = tried_incorrect.clone();
        let multi_selected = multi_selected.clone();
        let multi_feedback = multi_feedback.clone();
        let persist_session = persist_session.clone();

        Callback::from(move |(items, cfg): (Vec<QuizItem>, QuizConfig)| {
            if items.is_empty() {
                return;
            }
            let new_session = SavedQuizSession {
                items,
                current_index: 0,
                solved_ids: HashSet::new(),
                wrong_ids: HashSet::new(),
                stats_recorded_ids: HashSet::new(),
                correct_first_try: 0,
                config: cfg,
            };
            tried_incorrect.set(HashSet::new());
            multi_selected.set(HashSet::new());
            multi_feedback.set(None);
            saved_available.set(None);
            persist_session.emit(Some(new_session.clone()));
            session.set(Some(new_session));
            phase.set(QuizPhase::InProgress);
        })
    };

    let on_start_quiz = {
        let all_questions = all_questions.clone();
        let config = config.clone();
        let start_with_items = start_with_items.clone();
        Callback::from(move |_| {
            let matched = filter_questions_for_config(&all_questions, &config);
            let items = build_items(&matched, &config);
            start_with_items.emit((items, (*config).clone()));
        })
    };

    let on_retry_wrong = {
        let session = session.clone();
        let all_questions = all_questions.clone();
        let start_with_items = start_with_items.clone();
        Callback::from(move |_| {
            if let Some(s) = &*session {
                let wrong: Vec<&Question> = all_questions
                    .iter()
                    .filter(|q| s.wrong_ids.contains(&q.id))
                    .collect();
                let items = build_items(&wrong, &s.config);
                start_with_items.emit((items, s.config.clone()));
            }
        })
    };

    let on_resume_saved = {
        let saved_available = saved_available.clone();
        let session = session.clone();
        let phase = phase.clone();
        let tried_incorrect = tried_incorrect.clone();
        let multi_selected = multi_selected.clone();
        let multi_feedback = multi_feedback.clone();
        Callback::from(move |_| {
            if let Some(saved) = (*saved_available).clone() {
                tried_incorrect.set(HashSet::new());
                multi_selected.set(HashSet::new());
                multi_feedback.set(None);
                session.set(Some(saved));
                saved_available.set(None);
                phase.set(QuizPhase::InProgress);
            }
        })
    };

    let on_discard_saved = {
        let saved_available = saved_available.clone();
        let persist_session = persist_session.clone();
        Callback::from(move |_| {
            persist_session.emit(None);
            saved_available.set(None);
        })
    };

    let record_stat = {
        let all_questions = all_questions.clone();
        Callback::from(move |(q_id, is_correct): (String, bool)| {
            let mut list = (*all_questions).clone();
            if let Some(q) = list.iter_mut().find(|q| q.id == q_id) {
                q.attempt_count += 1;
                if is_correct {
                    q.correct_count += 1;
                }
                q.last_attempt = Some(chrono::Utc::now());
            }
            all_questions.set(list);
            spawn_local(async move {
                let _ = QuestionService::increment_stats(&q_id, is_correct).await;
            });
        })
    };

    let on_toggle_bookmark = {
        let all_questions = all_questions.clone();
        Callback::from(move |(q_id, next): (String, bool)| {
            let mut list = (*all_questions).clone();
            if let Some(q) = list.iter_mut().find(|q| q.id == q_id) {
                q.is_bookmarked = next;
            }
            all_questions.set(list);
            spawn_local(async move {
                let _ = QuestionService::set_bookmarked(&q_id, next).await;
            });
        })
    };

    // 현재 문제 및 정렬된 보기 조회
    let current_pair: Option<(QuizItem, Question)> = if *phase == QuizPhase::InProgress {
        session.as_ref().and_then(|s| {
            let item = s.items.get(s.current_index)?.clone();
            let q = all_questions
                .iter()
                .find(|q| q.id == item.question_id)?
                .clone();
            Some((item, q))
        })
    } else {
        None
    };

    let on_option_click = {
        let session = session.clone();
        let all_questions = all_questions.clone();
        let tried_incorrect = tried_incorrect.clone();
        let multi_selected = multi_selected.clone();
        let multi_feedback = multi_feedback.clone();
        let record_stat = record_stat.clone();
        let persist_session = persist_session.clone();

        Callback::from(move |option: QuestionOption| {
            let Some(mut s) = (*session).clone() else {
                return;
            };
            let Some(item) = s.items.get(s.current_index) else {
                return;
            };
            let q_id = item.question_id.clone();
            if s.solved_ids.contains(&q_id) {
                return;
            }
            let Some(question) = all_questions.iter().find(|q| q.id == q_id) else {
                return;
            };
            let is_multi = question.options.iter().filter(|o| o.is_correct).count() > 1;

            if is_multi {
                let mut next = (*multi_selected).clone();
                if !next.remove(&option.id) {
                    next.insert(option.id);
                }
                multi_selected.set(next);
                multi_feedback.set(None);
                return;
            }

            if option.is_correct {
                let is_first_try = !s.stats_recorded_ids.contains(&q_id);
                s.solved_ids.insert(q_id.clone());
                if is_first_try {
                    s.stats_recorded_ids.insert(q_id.clone());
                    s.correct_first_try += 1;
                    record_stat.emit((q_id, true));
                }
                persist_session.emit(Some(s.clone()));
                session.set(Some(s));
            } else if !tried_incorrect.contains(&option.id) {
                let mut next_tried = (*tried_incorrect).clone();
                next_tried.insert(option.id);
                tried_incorrect.set(next_tried);

                if !s.stats_recorded_ids.contains(&q_id) {
                    s.stats_recorded_ids.insert(q_id.clone());
                    s.wrong_ids.insert(q_id.clone());
                    record_stat.emit((q_id, false));
                    persist_session.emit(Some(s.clone()));
                    session.set(Some(s));
                }
            }
        })
    };

    let on_check_multi = {
        let session = session.clone();
        let all_questions = all_questions.clone();
        let multi_selected = multi_selected.clone();
        let multi_feedback = multi_feedback.clone();
        let record_stat = record_stat.clone();
        let persist_session = persist_session.clone();

        Callback::from(move |_| {
            let Some(mut s) = (*session).clone() else {
                return;
            };
            let Some(item) = s.items.get(s.current_index) else {
                return;
            };
            let q_id = item.question_id.clone();
            if s.solved_ids.contains(&q_id) {
                return;
            }
            let Some(question) = all_questions.iter().find(|q| q.id == q_id) else {
                return;
            };
            let correct_set: HashSet<String> = question
                .options
                .iter()
                .filter(|o| o.is_correct)
                .map(|o| o.id.clone())
                .collect();

            if multi_selected.is_empty() {
                multi_feedback.set(Some("보기를 최소 1개 이상 선택해주세요.".to_string()));
                return;
            }

            let is_exact = *multi_selected == correct_set;
            let first_try = !s.stats_recorded_ids.contains(&q_id);
            if first_try {
                s.stats_recorded_ids.insert(q_id.clone());
                if is_exact {
                    s.correct_first_try += 1;
                } else {
                    s.wrong_ids.insert(q_id.clone());
                }
                record_stat.emit((q_id.clone(), is_exact));
            }

            if is_exact {
                s.solved_ids.insert(q_id);
                multi_feedback.set(None);
            } else {
                multi_feedback.set(Some(format!(
                    "오답입니다. 정답은 총 {}개입니다. 다시 선택해보세요.",
                    correct_set.len()
                )));
            }
            persist_session.emit(Some(s.clone()));
            session.set(Some(s));
        })
    };

    let move_to_index = {
        let session = session.clone();
        let phase = phase.clone();
        let tried_incorrect = tried_incorrect.clone();
        let multi_selected = multi_selected.clone();
        let multi_feedback = multi_feedback.clone();
        let persist_session = persist_session.clone();

        Callback::from(move |next_index: usize| {
            let Some(mut s) = (*session).clone() else {
                return;
            };
            if next_index >= s.items.len() {
                persist_session.emit(None);
                phase.set(QuizPhase::Completed);
                return;
            }
            s.current_index = next_index;
            tried_incorrect.set(HashSet::new());
            multi_selected.set(HashSet::new());
            multi_feedback.set(None);
            persist_session.emit(Some(s.clone()));
            session.set(Some(s));
        })
    };

    // 키보드 단축키 (1~9 보기 선택, Enter/Space 다음 문제 or 복수정답 확인)
    {
        let phase = phase.clone();
        let session = session.clone();
        let all_questions = all_questions.clone();
        let on_option_click = on_option_click.clone();
        let on_check_multi = on_check_multi.clone();
        let move_to_index = move_to_index.clone();

        use_effect_with(
            (
                (*phase).clone(),
                session.as_ref().map(|s| {
                    (
                        s.current_index,
                        s.solved_ids.len(),
                        s.items.len(),
                    )
                }),
            ),
            move |_| {
                let listener = window().map(|win| {
                    EventListener::new(&win, "keydown", move |ev| {
                        if *phase != QuizPhase::InProgress {
                            return;
                        }
                        let Ok(kb) = ev.clone().dyn_into::<KeyboardEvent>() else {
                            return;
                        };
                        if kb.ctrl_key() || kb.alt_key() || kb.meta_key() {
                            return;
                        }
                        let Some(s) = (*session).clone() else {
                            return;
                        };
                        let Some(item) = s.items.get(s.current_index) else {
                            return;
                        };
                        let Some(q) = all_questions.iter().find(|q| q.id == item.question_id)
                        else {
                            return;
                        };
                        let is_solved = s.solved_ids.contains(&q.id);
                        let is_multi = q.options.iter().filter(|o| o.is_correct).count() > 1;
                        let key = kb.key();

                        if let Ok(num) = key.parse::<usize>() {
                            if (1..=9).contains(&num) && !is_solved {
                                let opts = ordered_options(q, &item.option_order);
                                if let Some(opt) = opts.get(num - 1) {
                                    kb.prevent_default();
                                    on_option_click.emit((*opt).clone());
                                }
                            }
                        } else if key == "Enter" || key == " " {
                            if is_solved {
                                kb.prevent_default();
                                move_to_index.emit(s.current_index + 1);
                            } else if is_multi && key == "Enter" {
                                kb.prevent_default();
                                on_check_multi.emit(());
                            }
                        }
                    })
                });
                move || drop(listener)
            },
        );
    }

    let all_tags: Vec<String> = {
        let mut set = BTreeSet::new();
        for q in all_questions.iter() {
            for t in &q.tags {
                if !t.trim().is_empty() {
                    set.insert(t.trim().to_string());
                }
            }
        }
        set.into_iter().collect()
    };

    let matched_count = filter_questions_for_config(&all_questions, &config).len();

    html! {
        <div class="max-w-4xl mx-auto px-4 py-5 sm:p-6">
            {match *phase {
                QuizPhase::Loading => html! {
                    <div class="text-center py-12"><p class="text-gray-500">{"문제를 불러오는 중..."}</p></div>
                },

                QuizPhase::NoQuestions => html! {
                    <div class="text-center py-12 space-y-4">
                        if let Some(err) = &*error {
                            <p class="text-red-600">{format!("오류: {}", err)}</p>
                        } else {
                            <p class="text-gray-500">{"아직 등록된 문제가 없습니다."}</p>
                        }
                        <Link<Route> to={Route::NewQuestionForCertificate { certificate_id: cert_id.clone() }}>
                            <button class="bg-blue-600 text-white px-4 py-2 rounded-md hover:bg-blue-700">{"문제 만들기"}</button>
                        </Link<Route>>
                    </div>
                },

                QuizPhase::Setup => html! {
                    <div class="space-y-6">
                        <div class="flex items-center justify-between">
                            <div>
                                <h2 class="text-2xl font-bold text-gray-900">{"퀴즈 설정"}</h2>
                                if let Some(cert) = &*certificate {
                                    <p class="text-sm text-gray-500 mt-1">{format!("{} · 전체 {}문제", cert.name, all_questions.len())}</p>
                                }
                            </div>
                            <Link<Route> to={Route::CertificateDetail { id: cert_id.clone() }} classes="text-sm text-gray-600 hover:text-gray-900">
                                {"← 돌아가기"}
                            </Link<Route>>
                        </div>

                        if saved_available.is_some() {
                            <div class="bg-amber-50 border border-amber-200 rounded-lg p-4 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                                <div>
                                    <p class="text-sm font-medium text-amber-900">{"진행 중이던 퀴즈가 있습니다"}</p>
                                    {if let Some(saved) = &*saved_available {
                                        html! {
                                            <p class="text-xs text-amber-700 mt-0.5">
                                                {format!("{} / {}번 문제 진행 중", (saved.current_index + 1).min(saved.items.len()), saved.items.len())}
                                            </p>
                                        }
                                    } else { html! {} }}
                                </div>
                                <div class="flex gap-2">
                                    <button onclick={on_resume_saved} class="px-3 py-1.5 bg-amber-600 text-white text-sm rounded-md hover:bg-amber-700">
                                        {"이어서 풀기"}
                                    </button>
                                    <button onclick={on_discard_saved} class="px-3 py-1.5 bg-white border border-amber-300 text-amber-800 text-sm rounded-md hover:bg-amber-100">
                                        {"삭제"}
                                    </button>
                                </div>
                            </div>
                        }

                        <div class="bg-white shadow rounded-lg p-6 space-y-6">
                            <div>
                                <label class="block text-sm font-medium text-gray-700 mb-2">{"출제 모드"}</label>
                                <div class="grid grid-cols-2 sm:grid-cols-3 gap-2">
                                    {for [
                                        (QuizMode::All, "전체 문제"),
                                        (QuizMode::Unattempted, "미풀이만"),
                                        (QuizMode::Weak, "취약(정답률 <60%)"),
                                        (QuizMode::Bookmarked, "★ 북마크만"),
                                        (QuizMode::OldestReview, "오래 안 푼 순"),
                                    ].into_iter().map(|(mode, label)| {
                                        let active = config.mode == mode;
                                        let config = config.clone();
                                        html! {
                                            <button
                                                type="button"
                                                onclick={move |_| {
                                                    let mut c = (*config).clone();
                                                    c.mode = mode;
                                                    config.set(c);
                                                }}
                                                class={if active {
                                                    "px-3 py-2 rounded-md text-sm font-medium bg-blue-600 text-white border border-blue-600"
                                                } else {
                                                    "px-3 py-2 rounded-md text-sm font-medium bg-white text-gray-700 border border-gray-300 hover:bg-gray-50"
                                                }}
                                            >
                                                {label}
                                            </button>
                                        }
                                    })}
                                </div>
                            </div>

                            <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                                <div>
                                    <label class="block text-sm font-medium text-gray-700 mb-1">{"태그 필터"}</label>
                                    <select
                                        onchange={{
                                            let config = config.clone();
                                            move |e: Event| {
                                                if let Some(sel) = e.target_dyn_into::<HtmlSelectElement>() {
                                                    let mut c = (*config).clone();
                                                    c.tag = sel.value();
                                                    config.set(c);
                                                }
                                            }
                                        }}
                                        class="block w-full rounded-md border-gray-300 p-2 border text-sm"
                                    >
                                        <option value="" selected={config.tag.is_empty()}>{"모든 태그"}</option>
                                        {for all_tags.iter().map(|tag| {
                                            html! { <option value={tag.clone()} selected={config.tag == *tag}>{format!("#{}", tag)}</option> }
                                        })}
                                    </select>
                                </div>

                                <div>
                                    <label class="block text-sm font-medium text-gray-700 mb-1">{"문항 수"}</label>
                                    <select
                                        onchange={{
                                            let config = config.clone();
                                            move |e: Event| {
                                                if let Some(sel) = e.target_dyn_into::<HtmlSelectElement>() {
                                                    let mut c = (*config).clone();
                                                    c.limit = sel.value().parse::<usize>().ok();
                                                    config.set(c);
                                                }
                                            }
                                        }}
                                        class="block w-full rounded-md border-gray-300 p-2 border text-sm"
                                    >
                                        <option value="" selected={config.limit.is_none()}>{"전체"}</option>
                                        <option value="10" selected={config.limit == Some(10)}>{"10문제"}</option>
                                        <option value="20" selected={config.limit == Some(20)}>{"20문제"}</option>
                                        <option value="50" selected={config.limit == Some(50)}>{"50문제"}</option>
                                    </select>
                                </div>
                            </div>

                            <div class="flex flex-wrap gap-6">
                                <label class="inline-flex items-center gap-2 text-sm text-gray-700 cursor-pointer">
                                    <input
                                        type="checkbox"
                                        checked={config.shuffle_questions}
                                        disabled={config.mode == QuizMode::OldestReview}
                                        onchange={{
                                            let config = config.clone();
                                            move |_| {
                                                let mut c = (*config).clone();
                                                c.shuffle_questions = !c.shuffle_questions;
                                                config.set(c);
                                            }
                                        }}
                                        class="rounded border-gray-300 text-blue-600"
                                    />
                                    {"문제 순서 섞기"}
                                </label>
                                <label class="inline-flex items-center gap-2 text-sm text-gray-700 cursor-pointer">
                                    <input
                                        type="checkbox"
                                        checked={config.shuffle_options}
                                        onchange={{
                                            let config = config.clone();
                                            move |_| {
                                                let mut c = (*config).clone();
                                                c.shuffle_options = !c.shuffle_options;
                                                config.set(c);
                                            }
                                        }}
                                        class="rounded border-gray-300 text-blue-600"
                                    />
                                    {"보기 순서 섞기"}
                                </label>
                            </div>

                            <div class="pt-2 border-t border-gray-100 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                                <p class="text-sm text-gray-600">
                                    {format!("조건에 맞는 문제: {}개", matched_count)}
                                    if let Some(limit) = config.limit {
                                        if matched_count > limit {
                                            <span>{format!(" (최대 {}문제 출제)", limit)}</span>
                                        }
                                    }
                                </p>
                                <button
                                    onclick={on_start_quiz}
                                    disabled={matched_count == 0}
                                    class="px-6 py-2.5 bg-blue-600 text-white font-medium rounded-md hover:bg-blue-700 disabled:opacity-50"
                                >
                                    {"퀴즈 시작"}
                                </button>
                            </div>
                        </div>
                    </div>
                },

                QuizPhase::InProgress => {
                    if let (Some(s), Some((item, question))) = (session.as_ref(), current_pair.as_ref()) {
                        let is_solved = s.solved_ids.contains(&question.id);
                        let is_multi = question.options.iter().filter(|o| o.is_correct).count() > 1;
                        let opts = ordered_options(question, &item.option_order);
                        let total = s.items.len();
                        let progress = (s.current_index + 1) * 100 / total.max(1);
                        let q_id_bm = question.id.clone();
                        let is_bm = question.is_bookmarked;

                        html! {
                            <div>
                                <div class="mb-4">
                                    <div class="flex justify-between items-center text-sm text-gray-600 mb-2">
                                        <span>{format!("문제 {} / {}", s.current_index + 1, total)}</span>
                                        <div class="flex items-center gap-3">
                                            if let Some(cert) = &*certificate {
                                                <span>{&cert.name}</span>
                                            }
                                            <span class="hidden sm:inline text-xs text-gray-400">{"단축키: 1~4 선택 · Enter 다음"}</span>
                                        </div>
                                    </div>
                                    <div class="w-full bg-gray-200 rounded-full h-2">
                                        <div class="bg-blue-600 h-2 rounded-full transition-all duration-300" style={format!("width: {}%", progress)} />
                                    </div>
                                </div>

                                <div class="bg-white shadow rounded-lg p-6 mb-6">
                                    <div class="flex flex-wrap items-center justify-between gap-2 mb-4 pb-3 border-b border-gray-100">
                                        <div class="flex flex-wrap items-center gap-2">
                                            <button
                                                type="button"
                                                onclick={let on_toggle_bookmark = on_toggle_bookmark.clone(); move |_| on_toggle_bookmark.emit((q_id_bm.clone(), !is_bm))}
                                                class={if is_bm {
                                                    "px-2 py-0.5 rounded text-sm bg-amber-100 text-amber-700 font-medium"
                                                } else {
                                                    "px-2 py-0.5 rounded text-sm bg-gray-100 text-gray-500 hover:text-amber-600"
                                                }}
                                            >
                                                {if is_bm { "★ 북마크됨" } else { "☆ 북마크" }}
                                            </button>
                                            if is_multi {
                                                <span class="px-2 py-0.5 rounded text-xs font-medium bg-indigo-100 text-indigo-700">{"복수 정답"}</span>
                                            }
                                            {for question.tags.iter().map(|t| {
                                                html! { <span class="px-2 py-0.5 rounded text-xs bg-blue-50 text-blue-700">{format!("#{}", t)}</span> }
                                            })}
                                        </div>
                                        <Link<Route> to={Route::EditQuestion { id: question.id.clone() }} classes="text-xs text-blue-600 hover:text-blue-800">
                                            {"이 문제 수정"}
                                        </Link<Route>>
                                    </div>

                                    <div class="text-lg font-medium text-gray-900 mb-5">
                                        <Markdown content={question.content.clone()} />
                                    </div>

                                    <div class="space-y-3">
                                        {for opts.iter().enumerate().map(|(idx, option)| {
                                            let on_option_click = on_option_click.clone();
                                            let option_clone = (*option).clone();

                                            let is_tried_incorrect = tried_incorrect.contains(&option.id);
                                            let is_multi_checked = multi_selected.contains(&option.id);
                                            let show_correct = is_solved && option.is_correct;

                                            let mut classes = "p-4 rounded-lg border-2 transition-all".to_string();
                                            let is_clickable = !is_solved && (!is_tried_incorrect || is_multi);

                                            if show_correct {
                                                classes.push_str(" border-green-500 bg-green-50");
                                            } else if is_tried_incorrect {
                                                classes.push_str(" border-red-500 bg-red-50 cursor-not-allowed");
                                            } else if is_multi_checked {
                                                classes.push_str(" border-blue-500 bg-blue-50 cursor-pointer");
                                            } else if is_solved {
                                                classes.push_str(" border-gray-200 bg-gray-50 cursor-not-allowed");
                                            } else {
                                                classes.push_str(" border-gray-200 hover:border-blue-400 cursor-pointer");
                                            }

                                            html! {
                                                <div
                                                    key={option.id.clone()}
                                                    onclick={if is_clickable { Some(Callback::from(move |_| on_option_click.emit(option_clone.clone()))) } else { None }}
                                                    class={classes}
                                                >
                                                    <div class="flex items-start">
                                                        <span class="mr-3 font-medium pt-0.5 shrink-0 text-gray-600">{format!("{}.", idx + 1)}</span>
                                                        <div class="flex-1 min-w-0">
                                                            <Markdown content={option.content.clone()} />
                                                            if (is_solved || is_tried_incorrect) && !option.explanation.is_empty() {
                                                                <div class="mt-2 text-sm text-gray-600 bg-white p-2 rounded border border-gray-100">
                                                                    <Markdown content={option.explanation.clone()} />
                                                                </div>
                                                            }
                                                        </div>
                                                        if show_correct {
                                                            <span class="ml-2 text-green-600 font-bold shrink-0">{"✓"}</span>
                                                        } else if is_tried_incorrect {
                                                            <span class="ml-2 text-red-600 font-bold shrink-0">{"✗"}</span>
                                                        } else if is_multi && is_multi_checked {
                                                            <span class="ml-2 text-blue-600 font-bold shrink-0">{"●"}</span>
                                                        }
                                                    </div>
                                                </div>
                                            }
                                        })}
                                    </div>

                                    if is_multi && !is_solved {
                                        <div class="mt-4 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-2">
                                            if let Some(fb) = &*multi_feedback {
                                                <p class="text-sm text-red-600">{fb}</p>
                                            } else {
                                                <p class="text-xs text-gray-500">{"정답이라고 생각하는 보기를 모두 선택한 뒤 확인하세요."}</p>
                                            }
                                            <button
                                                onclick={let on_check_multi = on_check_multi.clone(); move |_| on_check_multi.emit(())}
                                                class="px-5 py-2 bg-blue-600 text-white text-sm font-medium rounded-md hover:bg-blue-700"
                                            >
                                                {"정답 확인"}
                                            </button>
                                        </div>
                                    }

                                    if is_solved && !question.explanation.is_empty() {
                                        <div class="mt-6 p-4 bg-gray-50 rounded-lg border border-gray-200">
                                            <h4 class="font-medium text-gray-900 mb-2">{"전체 해설"}</h4>
                                            <Markdown content={question.explanation.clone()} />
                                        </div>
                                    }
                                </div>

                                <div class="flex flex-wrap items-center justify-between gap-2">
                                    <div class="flex items-center gap-3">
                                        <button
                                            onclick={let phase = phase.clone(); move |_| phase.set(QuizPhase::Setup)}
                                            class="text-sm text-gray-600 hover:text-gray-900"
                                        >
                                            {"← 설정"}
                                        </button>
                                        <button
                                            onclick={{
                                                let move_to_index = move_to_index.clone();
                                                let idx = s.current_index;
                                                move |_| move_to_index.emit(idx.saturating_sub(1))
                                            }}
                                            disabled={s.current_index == 0}
                                            class="px-3 py-1.5 text-sm border border-gray-300 rounded-md bg-white text-gray-700 hover:bg-gray-50 disabled:opacity-40"
                                        >
                                            {"이전"}
                                        </button>
                                    </div>

                                    <div class="flex items-center gap-2">
                                        if !is_solved {
                                            <button
                                                onclick={{
                                                    let move_to_index = move_to_index.clone();
                                                    let idx = s.current_index;
                                                    move |_| move_to_index.emit(idx + 1)
                                                }}
                                                class="px-4 py-2 text-sm border border-gray-300 rounded-md bg-white text-gray-600 hover:bg-gray-50"
                                            >
                                                {"건너뛰기"}
                                            </button>
                                        } else {
                                            <button
                                                onclick={{
                                                    let move_to_index = move_to_index.clone();
                                                    let idx = s.current_index;
                                                    move |_| move_to_index.emit(idx + 1)
                                                }}
                                                class="bg-blue-600 text-white px-6 py-2 rounded-md text-sm font-medium hover:bg-blue-700"
                                            >
                                                {if s.current_index + 1 == total { "결과 보기" } else { "다음 문제" }}
                                            </button>
                                        }
                                    </div>
                                </div>
                            </div>
                        }
                    } else {
                        html! {}
                    }
                },

                QuizPhase::Completed => {
                    let (total, correct, wrong_count) = match &*session {
                        Some(s) => (s.items.len(), s.correct_first_try, s.wrong_ids.len()),
                        None => (0, 0, 0),
                    };
                    html! {
                        <div class="bg-white shadow rounded-lg p-8 text-center space-y-6">
                            <h2 class="text-2xl font-bold text-gray-900">{"퀴즈 완료!"}</h2>
                            <div>
                                <p class="text-4xl font-bold text-blue-600 mb-2">{format!("{}/{}", correct, total)}</p>
                                <p class="text-gray-600">
                                    {match (correct * 100).checked_div(total) {
                                        Some(rate) => format!("첫 시도 정답률: {}% (오답 {}문제)", rate, wrong_count),
                                        None => "정답률: 0%".to_string(),
                                    }}
                                </p>
                            </div>
                            <div class="space-y-3 max-w-sm mx-auto">
                                if wrong_count > 0 {
                                    <button
                                        onclick={on_retry_wrong}
                                        class="w-full bg-red-600 text-white px-6 py-3 rounded-md hover:bg-red-700 font-medium"
                                    >
                                        {format!("틀린 문제 {}개만 다시 풀기", wrong_count)}
                                    </button>
                                }
                                <button
                                    onclick={on_start_quiz}
                                    class="w-full bg-blue-600 text-white px-6 py-3 rounded-md hover:bg-blue-700 font-medium"
                                >
                                    {"같은 설정으로 다시 풀기"}
                                </button>
                                <button
                                    onclick={let phase = phase.clone(); move |_| phase.set(QuizPhase::Setup)}
                                    class="w-full bg-gray-100 text-gray-700 px-6 py-3 rounded-md hover:bg-gray-200 font-medium"
                                >
                                    {"퀴즈 설정으로"}
                                </button>
                                <Link<Route> to={Route::CertificateDetail { id: cert_id.clone() }} classes="block">
                                    <button class="w-full bg-white border border-gray-300 text-gray-700 px-6 py-3 rounded-md hover:bg-gray-50">
                                        {"자격증 페이지로"}
                                    </button>
                                </Link<Route>>
                            </div>
                        </div>
                    }
                },
            }}
        </div>
    }
}
