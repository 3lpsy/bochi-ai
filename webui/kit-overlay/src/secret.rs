use bochi_ai_webui_kit_core::{Icon, IconName, copy_text};
use bochi_ai_webui_kit_form::Checkbox;
use dioxus::{core::Runtime, prelude::*};
use std::{cell::RefCell, rc::Rc};

/// Shows a credential once. Escape does nothing; Done unlocks after Copy or the stored checkbox.
#[component]
pub fn SecretModal(
    title: String,
    secret: String,
    ondone: EventHandler<()>,
    /// A usage example with the secret in it, such as a curl call.
    snippet: Option<String>,
) -> Element {
    let mut stored = use_signal(|| false);
    let mut copied = use_signal(|| false);
    let mut copy_blocked = use_signal(|| false);
    let mut mounted = use_signal(|| None::<Rc<MountedData>>);
    let close_guard = use_hook(|| Rc::new(RefCell::new(None::<super::dialog::DialogCloseGuard>)));
    {
        let close_guard = close_guard.clone();
        use_drop(move || {
            close_guard.borrow_mut().take();
        });
    }
    // Toasts sit under the modal's backdrop, so copy status renders inline inside the dialog.
    let copy = move |text: String| async move {
        if copy_text(&text).await {
            stored.set(true);
            copied.set(true);
            copy_blocked.set(false);
        } else {
            copy_blocked.set(true);
        }
    };
    let value = secret.clone();
    rsx! {
        dialog {
            class: "modal secret",
            aria_label: "{title}",
            onmounted: move |event| {
                mounted.set(Some(event.data()));
                // Chromium's double-Escape bypasses oncancel; reopen until the user confirms storage.
                let onclose = Runtime::wrap_closure(move |()| {
                    if *stored.peek() {
                        ondone.call(());
                    } else if let Some(dialog) = mounted.peek().as_deref() {
                        super::dialog::show_mounted(dialog);
                    }
                });
                *close_guard.borrow_mut() = super::dialog::show_with_close(&event, onclose);
            },
            oncancel: move |event| event.prevent_default(),
            header { class: "modal-head", h2 { "{title}" } }
            div { class: "modal-body",
                p { class: "notice warn",
                    Icon { name: IconName::Alert }
                    "This is the only time the full key is shown. Store it before closing."
                }
                div { class: "secret-value",
                    code { "{secret}" }
                    button {
                        r#type: "button",
                        class: "button",
                        onclick: move |_| copy(value.clone()),
                        Icon { name: if copied() { IconName::Check } else { IconName::Copy } }
                        if copied() { "Copied" } else { "Copy" }
                    }
                }
                if copy_blocked() {
                    p { class: "notice warn", role: "alert",
                        Icon { name: IconName::Alert }
                        "The browser blocked the clipboard. Select the value and copy it."
                    }
                }
                if let Some(snippet) = snippet {
                    div { class: "snippet",
                        span { class: "field-label", "Try it" }
                        pre { "{snippet}" }
                    }
                }
                Checkbox {
                    checked: stored(),
                    onchange: move |on| stored.set(on),
                    "I stored this key somewhere safe"
                }
            }
            footer { class: "modal-actions",
                button {
                    r#type: "button",
                    class: "button primary",
                    disabled: !stored(),
                    onclick: move |_| ondone.call(()),
                    "Done"
                }
            }
        }
    }
}
