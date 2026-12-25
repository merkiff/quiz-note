use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct ConfirmModalProps {
    pub open: bool,
    pub title: String,
    pub message: String,
    #[prop_or_else(|| "확인".to_string())]
    pub confirm_label: String,
    #[prop_or_else(|| "취소".to_string())]
    pub cancel_label: String,
    #[prop_or(true)]
    pub danger: bool,
    pub on_confirm: Callback<()>,
    pub on_cancel: Callback<()>,
}

#[function_component(ConfirmModal)]
pub fn confirm_modal(props: &ConfirmModalProps) -> Html {
    if !props.open {
        return html! {};
    }

    let on_confirm = {
        let cb = props.on_confirm.clone();
        Callback::from(move |_| cb.emit(()))
    };
    let on_cancel = {
        let cb = props.on_cancel.clone();
        Callback::from(move |_| cb.emit(()))
    };

    let confirm_class = if props.danger {
        "px-4 py-2 text-sm font-medium text-white bg-red-600 rounded-md hover:bg-red-700"
    } else {
        "px-4 py-2 text-sm font-medium text-white bg-blue-600 rounded-md hover:bg-blue-700"
    };

    html! {
        <div
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
            onclick={on_cancel.clone()}
        >
            <div
                class="bg-white rounded-lg shadow-xl max-w-md w-full p-6 space-y-4"
                onclick={Callback::from(|e: MouseEvent| e.stop_propagation())}
                role="dialog"
                aria-modal="true"
            >
                <h3 class="text-lg font-semibold text-gray-900">{&props.title}</h3>
                <p class="text-sm text-gray-600 whitespace-pre-line">{&props.message}</p>
                <div class="flex justify-end space-x-3 pt-2">
                    <button
                        type="button"
                        onclick={on_cancel}
                        class="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-md hover:bg-gray-50"
                    >
                        {&props.cancel_label}
                    </button>
                    <button
                        type="button"
                        onclick={on_confirm}
                        class={confirm_class}
                    >
                        {&props.confirm_label}
                    </button>
                </div>
            </div>
        </div>
    }
}
