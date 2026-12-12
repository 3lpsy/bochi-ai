use dioxus::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlDialogElement;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;

/// Holds a `<dialog>`'s native `close` listener and detaches it on drop to avoid use-after-drop.
pub(crate) struct DialogCloseGuard {
    #[cfg(target_arch = "wasm32")]
    dialog: HtmlDialogElement,
    #[cfg(target_arch = "wasm32")]
    _closure: Closure<dyn Fn()>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for DialogCloseGuard {
    fn drop(&mut self) {
        self.dialog.set_onclose(None);
    }
}

/// Opens a mounted `<dialog>` as a modal, which traps focus and makes the page behind inert.
pub(crate) fn show(event: &MountedEvent) {
    show_mounted(event.data().as_ref());
}

/// Opens a mounted `<dialog>` as a modal and invokes `onclose` if the browser closes it natively.
pub(crate) fn show_with_close(
    event: &MountedEvent,
    onclose: impl Fn(()) + 'static,
) -> Option<DialogCloseGuard> {
    #[cfg(target_arch = "wasm32")]
    {
        let dialog = event
            .data()
            .downcast::<web_sys::Element>()
            .and_then(|element| element.dyn_ref::<HtmlDialogElement>().cloned())?;
        let closure = Closure::<dyn Fn()>::new(move || onclose(()));
        dialog.set_onclose(Some(closure.as_ref().unchecked_ref()));
        let _ = dialog.show_modal();
        Some(DialogCloseGuard {
            dialog,
            _closure: closure,
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (event, onclose);
        None
    }
}

/// Re-opens a previously mounted `<dialog>` element when a browser forcibly dismisses it.
pub(crate) fn show_mounted(mounted: &MountedData) {
    if let Some(dialog) = mounted
        .downcast::<web_sys::Element>()
        .and_then(|element| element.dyn_ref::<HtmlDialogElement>())
    {
        let _ = dialog.show_modal();
    }
}
