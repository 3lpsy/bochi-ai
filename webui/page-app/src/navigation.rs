use dioxus::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{HtmlDialogElement, HtmlElement};

fn dialog() -> Option<HtmlDialogElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id("nav-dialog")?
        .dyn_into()
        .ok()
}
pub(super) fn close() {
    if let Some(dialog) = dialog() {
        dialog.close();
    }
}

#[component]
pub(super) fn MobileNavigation(dismiss: EventHandler<()>, children: Element) -> Element {
    // A modal drawer must release the page if its desktop sidebar replaces it during rotation.
    let media_watch = use_hook(|| {
        let media = web_sys::window()?
            .match_media("(min-width: 901px)")
            .ok()??;
        let listener = Closure::<dyn Fn()>::new(close);
        media
            .add_event_listener_with_callback("change", listener.as_ref().unchecked_ref())
            .ok()?;
        Some(std::rc::Rc::new((media, listener)))
    });
    use_drop(move || {
        if let Some(panel) = dialog() {
            panel.set_onclose(None);
        }
        if let Some(watch) = media_watch {
            let (media, listener) = watch.as_ref();
            let _ = media
                .remove_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
        }
    });
    let on_close = use_hook(move || {
        std::rc::Rc::new(Closure::<dyn Fn()>::new(move || {
            dismiss.call(());
            if let Some(trigger) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|doc| doc.get_element_by_id("nav-trigger"))
                .and_then(|node| node.dyn_into::<HtmlElement>().ok())
            {
                let _ = trigger.focus();
            }
        }))
    });
    rsx! {
        dialog {
            id: "nav-dialog",
            aria_label: "Gateway navigation",
            onmounted: move |_| {
                if let Some(panel) = dialog() {
                    panel.set_onclose(Some(on_close.as_ref().as_ref().unchecked_ref()));
                    if panel.show_modal().is_err() {
                        dismiss.call(());
                    }
                }
            },
            onclick: move |event| {
                if let Some(panel) = dialog() {
                    let bounds = panel.get_bounding_client_rect();
                    let position = event.client_coordinates();
                    if position.x >= bounds.right() || position.y >= bounds.bottom() {
                        panel.close();
                    }
                }
            },
            {children}
        }
    }
}
