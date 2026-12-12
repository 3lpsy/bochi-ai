//! The browser side of form pages: the draft stash, the leave guards and focusing the first bad field.
//! Off wasm32 these do nothing, so native checks and tests build.

#[cfg(target_arch = "wasm32")]
mod web {
    use bochi_ai_webui_kit_core::DRAFT_PREFIX;
    use dioxus::prelude::MountedData;
    use std::cell::Cell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{
        Element, Event, HtmlElement, MouseEvent, ScrollIntoViewOptions, ScrollLogicalPosition,
    };

    /// The stash key scopes the page address by signed-in user so drafts never cross accounts.
    fn key(owner: &str) -> Option<String> {
        if owner.is_empty() {
            return None;
        }
        let location = web_sys::window()?.location();
        Some(format!(
            "{DRAFT_PREFIX}{owner}:{}{}",
            location.pathname().ok()?,
            location.search().ok()?
        ))
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.session_storage().ok().flatten()
    }

    pub fn stash(owner: &str, text: &str) {
        if let (Some(store), Some(key)) = (storage(), key(owner)) {
            let _ = store.set_item(&key, text);
        }
    }

    pub fn take_stash(owner: &str) -> Option<String> {
        let (store, key) = (storage()?, key(owner)?);
        let text = store.get_item(&key).ok().flatten()?;
        let _ = store.remove_item(&key);
        Some(text)
    }

    pub fn drop_stash(owner: &str) {
        if let (Some(store), Some(key)) = (storage(), key(owner)) {
            let _ = store.remove_item(&key);
        }
    }

    fn query_in_form(form: Option<&MountedData>, selector: &str) -> Option<Element> {
        if let Some(root) = form.and_then(|data| data.downcast::<Element>()) {
            return root.query_selector(selector).ok().flatten();
        }
        let doc = web_sys::window()?.document()?;
        doc.query_selector(&format!("dialog[open] form.form-page {selector}"))
            .ok()
            .flatten()
            .or_else(|| {
                doc.query_selector(&format!("form.form-page {selector}"))
                    .ok()
                    .flatten()
            })
    }

    pub fn focus_first_invalid(form: Option<&MountedData>) {
        let Some(element) = query_in_form(form, "[aria-invalid=true]")
            .and_then(|e| e.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        let options = ScrollIntoViewOptions::new();
        options.set_block(ScrollLogicalPosition::Center);
        element.scroll_into_view_with_scroll_into_view_options(&options);
        let _ = element.focus();
    }

    /// Brings a form's server error banner into view, since Save sits far below it.
    pub fn reveal_form_error(form: Option<&MountedData>) {
        if let Some(element) = query_in_form(form, ".form-error") {
            let options = ScrollIntoViewOptions::new();
            options.set_block(ScrollLogicalPosition::Center);
            element.scroll_into_view_with_scroll_into_view_options(&options);
        }
    }

    /// The page-wide listeners of one form: `beforeunload` and in-app link clicks, both live only
    /// while `active` holds. Dropping it removes them.
    pub struct LeaveGuard {
        pub active: Rc<Cell<bool>>,
        unload: Closure<dyn Fn(Event)>,
        click: Closure<dyn Fn(MouseEvent)>,
    }

    impl LeaveGuard {
        pub fn install(onleave: impl Fn(String) + 'static) -> Self {
            let active = Rc::new(Cell::new(false));
            let flag = active.clone();
            let unload = Closure::<dyn Fn(Event)>::new(move |event: Event| {
                if flag.get() {
                    event.prevent_default();
                    if let Some(event) = event.dyn_ref::<web_sys::BeforeUnloadEvent>() {
                        event.set_return_value("");
                    }
                }
            });
            let flag = active.clone();
            let click = Closure::<dyn Fn(MouseEvent)>::new(move |event: MouseEvent| {
                if !flag.get()
                    || event.button() != 0
                    || event.ctrl_key()
                    || event.meta_key()
                    || event.shift_key()
                    || event.alt_key()
                {
                    return;
                }
                if let Some(href) = guarded_link(&event) {
                    event.prevent_default();
                    event.stop_immediate_propagation();
                    onleave(href);
                }
            });
            if let Some(window) = web_sys::window() {
                let _ = window.add_event_listener_with_callback(
                    "beforeunload",
                    unload.as_ref().unchecked_ref(),
                );
                let _ = window.add_event_listener_with_callback_and_bool(
                    "click",
                    click.as_ref().unchecked_ref(),
                    true,
                );
            }
            Self {
                active,
                unload,
                click,
            }
        }
    }

    impl Drop for LeaveGuard {
        fn drop(&mut self) {
            if let Some(window) = web_sys::window() {
                let _ = window.remove_event_listener_with_callback(
                    "beforeunload",
                    self.unload.as_ref().unchecked_ref(),
                );
                let _ = window.remove_event_listener_with_callback_and_bool(
                    "click",
                    self.click.as_ref().unchecked_ref(),
                    true,
                );
            }
        }
    }

    /// An in-app link that leaves this page. Cancel carries `data-discard`, and new tabs leave nothing.
    fn guarded_link(event: &MouseEvent) -> Option<String> {
        let target = event.target()?.dyn_into::<Element>().ok()?;
        let link = target.closest("a[href]").ok()??;
        if link.has_attribute("data-discard")
            || link.get_attribute("target").is_some_and(|t| t == "_blank")
        {
            return None;
        }
        let href = link.get_attribute("href")?;
        let here = web_sys::window()?.location().pathname().ok()?;
        (href.starts_with('/') && !href.starts_with("//") && href != here).then_some(href)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod web {
    use dioxus::prelude::MountedData;
    use std::cell::Cell;
    use std::rc::Rc;

    pub fn stash(_: &str, _: &str) {}
    pub fn take_stash(_: &str) -> Option<String> {
        None
    }
    pub fn drop_stash(_: &str) {}
    pub fn focus_first_invalid(_: Option<&MountedData>) {}
    pub fn reveal_form_error(_: Option<&MountedData>) {}

    pub struct LeaveGuard {
        pub active: Rc<Cell<bool>>,
    }

    impl LeaveGuard {
        pub fn install(_: impl Fn(String) + 'static) -> Self {
            Self {
                active: Rc::new(Cell::new(false)),
            }
        }
    }
}

pub(crate) use web::{
    LeaveGuard, drop_stash, focus_first_invalid, reveal_form_error, stash, take_stash,
};
