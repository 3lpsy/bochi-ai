use dioxus::{core::Runtime, prelude::*};
use std::{cell::RefCell, rc::Rc};

/// Asks before an in-app link drops unsaved changes, using the top-layer modal dialog.
#[component]
pub(crate) fn LeaveDialog(onstay: EventHandler<()>, onleave: EventHandler<()>) -> Element {
    let close_guard = use_hook(|| Rc::new(RefCell::new(None::<web::LeaveDialogGuard>)));
    {
        let close_guard = close_guard.clone();
        use_drop(move || {
            close_guard.borrow_mut().take();
        });
    }
    rsx! {
        dialog {
            class: "modal",
            role: "alertdialog",
            aria_label: "Leave without saving?",
            onmounted: move |event| {
                let close = Runtime::wrap_closure(move |()| onstay.call(()));
                *close_guard.borrow_mut() = web::show_leave_dialog(&event, close);
            },
            oncancel: move |event| {
                event.prevent_default();
                onstay.call(());
            },
            header { class: "modal-head", h2 { "Leave without saving?" } }
            div { class: "modal-body", p { "Your changes on this page are not saved yet." } }
            footer { class: "modal-actions",
                button { r#type: "button", class: "button", autofocus: true, onclick: move |_| onstay.call(()), "Keep editing" }
                button { r#type: "button", class: "button danger", onclick: move |_| onleave.call(()), "Leave" }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use dioxus::prelude::MountedEvent;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::Element;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(extends = Element)]
        type DialogElement;

        #[wasm_bindgen(method, js_name = showModal, catch)]
        fn show_modal(this: &DialogElement) -> Result<(), JsValue>;

        #[wasm_bindgen(method)]
        fn close(this: &DialogElement);

        #[wasm_bindgen(method, getter)]
        fn open(this: &DialogElement) -> bool;

        #[wasm_bindgen(method, setter = onclose)]
        fn set_onclose(this: &DialogElement, handler: &JsValue);
    }

    pub(super) struct LeaveDialogGuard {
        dialog: Element,
        _closure: Closure<dyn Fn()>,
    }

    impl Drop for LeaveDialogGuard {
        fn drop(&mut self) {
            self.dialog
                .unchecked_ref::<DialogElement>()
                .set_onclose(&JsValue::NULL);
        }
    }

    /// Opens `LeaveDialog` on the top layer and closes any open mobile nav drawer behind it.
    pub(super) fn show_leave_dialog(
        event: &MountedEvent,
        onclose: impl Fn(()) + 'static,
    ) -> Option<LeaveDialogGuard> {
        let guard = event
            .data()
            .downcast::<Element>()
            .filter(|element| element.tag_name().eq_ignore_ascii_case("DIALOG"))
            .cloned()
            .map(|element| {
                let closure = Closure::<dyn Fn()>::new(move || onclose(()));
                let dialog = element.unchecked_ref::<DialogElement>();
                dialog.set_onclose(closure.as_ref());
                let _ = dialog.show_modal();
                LeaveDialogGuard {
                    dialog: element,
                    _closure: closure,
                }
            });
        if let Some(nav) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("nav-dialog"))
            && nav.tag_name().eq_ignore_ascii_case("DIALOG")
        {
            let dialog = nav.unchecked_ref::<DialogElement>();
            if dialog.open() {
                dialog.close();
            }
        }
        guard
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod web {
    use dioxus::prelude::MountedEvent;

    pub(super) struct LeaveDialogGuard;

    pub(super) fn show_leave_dialog(
        _: &MountedEvent,
        _: impl Fn(()) + 'static,
    ) -> Option<LeaveDialogGuard> {
        None
    }
}
