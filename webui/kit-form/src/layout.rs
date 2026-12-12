use super::FormGuard;
use super::browser::{LeaveGuard, focus_first_invalid, reveal_form_error};
use super::leave_dialog::LeaveDialog;
use bochi_ai_webui_kit_core::{Icon, IconName, Toaster};
use dioxus::core::Runtime;
use dioxus::prelude::*;
use std::rc::Rc;

/// A titled group of fields with a one-line description on the left at wide widths.
#[component]
pub fn FormSection(title: String, description: Option<String>, children: Element) -> Element {
    rsx! {
        section { class: "form-section",
            div { class: "form-section-head",
                h2 { "{title}" }
                if let Some(text) = description {
                    p { "{text}" }
                }
            }
            div { class: "form-section-body", {children} }
        }
    }
}

/// A create or edit page body: sections, a form-level error, and a sticky Cancel and Save bar.
/// With a `guard` it asks before leaving unsaved changes; with `invalid` set it says so by Save
/// and moves focus to the first highlighted field. A server `error` shows by Save and as a toast.
#[component]
pub fn FormPage(
    onsubmit: EventHandler<()>,
    /// Where Cancel goes, usually the detail or list page.
    cancel: String,
    /// Replaces the Cancel link, for a form inside a drawer that closes instead of navigating.
    #[props(default)]
    oncancel: Option<EventHandler<()>>,
    submit: String,
    #[props(default)] busy: bool,
    error: Option<String>,
    /// From `FormDraft::guard`.
    guard: Option<FormGuard>,
    /// The field errors' summary, such as "Fix the highlighted fields."
    invalid: Option<String>,
    children: Element,
) -> Element {
    let mut leaving = use_signal(|| None::<String>);
    let mut attempts = use_signal(|| 0_u32);
    let mut form_el = use_signal(|| None::<Rc<MountedData>>);
    let notify = Runtime::wrap_closure(move |href: String| {
        let mut target = leaving;
        target.set(Some(href));
    });
    let listeners = use_hook(|| Rc::new(LeaveGuard::install(notify)));
    listeners.active.set(guard.is_some_and(|g| g.is_blocking()));
    let flagged = invalid.is_some();
    use_effect(use_reactive!(|flagged| {
        if attempts() > 0 && flagged {
            let form = form_el.peek().clone();
            spawn(async move { focus_first_invalid(form.as_deref()) });
        }
    }));
    let toaster = try_use_context::<Toaster>();
    let failure = error.filter(|text| !text.is_empty());
    let failed = failure.clone();
    use_effect(use_reactive!(|failed| {
        if let Some(text) = failed.filter(|_| *attempts.peek() > 0) {
            if let Some(toaster) = toaster {
                toaster.error(text);
            }
            let form = form_el.peek().clone();
            spawn(async move { reveal_form_error(form.as_deref()) });
        }
    }));
    let note = invalid.or_else(|| failure.clone());
    rsx! {
        form {
            class: "form-page",
            novalidate: true,
            onmounted: move |event| form_el.set(Some(event.data())),
            onsubmit: move |event| {
                event.prevent_default();
                // A drawer's form sits inside the page's DOM; its submit must not reach an outer form.
                event.stop_propagation();
                onsubmit.call(());
                attempts += 1;
            },
            if let Some(error) = failure {
                div { class: "form-error", role: "alert", "{error}" }
            }
            {children}
            footer { class: "form-footer",
                if let Some(note) = note {
                    p { class: "form-footer-note", role: "alert", Icon { name: IconName::Alert } "{note}" }
                }
                match oncancel {
                    Some(close) => rsx! { button { class: "button", r#type: "button", onclick: move |_| close.call(()), "Cancel" } },
                    None => rsx! { Link { class: "button", to: cancel, "data-discard": "true", "Cancel" } },
                }
                button { r#type: "submit", class: "button primary", disabled: busy,
                    if busy { "Saving…" } else { "{submit}" }
                }
            }
        }
        if let Some(href) = leaving() {
            LeaveDialog {
                onstay: move |_| leaving.set(None),
                onleave: move |_| {
                    leaving.set(None);
                    listeners.active.set(false);
                    navigator().push(href.clone());
                },
            }
        }
    }
}
