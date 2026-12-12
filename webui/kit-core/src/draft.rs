use dioxus::prelude::*;

/// Session-storage key prefix shared by form drafts and sign-out cleanup.
pub const DRAFT_PREFIX: &str = "bochi.draft:";

/// Signed-in user ID provided by the shell so form drafts never cross accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftOwner(pub String);

/// Provides `DraftOwner` to descendant forms. Key by user ID so switching accounts updates it.
#[component]
pub fn DraftOwnerProvider(owner: String, children: Element) -> Element {
    use_context_provider(|| DraftOwner(owner));
    children
}

/// Removes every stashed form draft (`bochi.draft:*`) from `sessionStorage`.
pub fn clear_drafts() {
    #[cfg(target_arch = "wasm32")]
    web::clear_prefix(DRAFT_PREFIX);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use js_sys::wasm_bindgen::{JsCast, JsValue};
    use js_sys::{Function, Reflect};

    pub(super) fn clear_prefix(prefix: &str) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Ok(storage) = Reflect::get(window.as_ref(), &JsValue::from_str("sessionStorage"))
        else {
            return;
        };
        if storage.is_null() || storage.is_undefined() {
            return;
        }
        let len = Reflect::get(&storage, &JsValue::from_str("length"))
            .ok()
            .and_then(|v| v.as_f64())
            .map(|n| n as u32)
            .unwrap_or(0);
        let Ok(key_fn) = Reflect::get(&storage, &JsValue::from_str("key"))
            .and_then(|v| v.dyn_into::<Function>())
        else {
            return;
        };
        let Ok(remove_fn) = Reflect::get(&storage, &JsValue::from_str("removeItem"))
            .and_then(|v| v.dyn_into::<Function>())
        else {
            return;
        };
        // Collect matching keys first so removals do not shift indices mid-scan.
        let mut keys = Vec::new();
        for index in 0..len {
            if let Ok(value) = key_fn.call1(&storage, &JsValue::from(index))
                && let Some(key) = value.as_string()
                && key.starts_with(prefix)
            {
                keys.push(key);
            }
        }
        for key in keys {
            let _ = remove_fn.call1(&storage, &JsValue::from_str(&key));
        }
    }
}
