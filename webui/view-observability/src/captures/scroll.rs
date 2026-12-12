pub(super) fn position() -> f64 {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        return window.scroll_y().unwrap_or_default();
    }
    0.0
}

pub(super) fn after_render(y: f64) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        use wasm_bindgen::{JsCast, closure::Closure};
        let browser = window.clone();
        // Dioxus commits visibility changes on the next frame. Restore after layout has settled.
        let callback = Closure::once_into_js(move || {
            let scroll = browser.clone();
            let restore = Closure::once_into_js(move || scroll.scroll_to_with_x_and_y(0.0, y));
            let _ = browser.request_animation_frame(restore.unchecked_ref());
        });
        let _ = window.request_animation_frame(callback.unchecked_ref());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = y;
}

/// On a phone the reader replaces the results. On desktop keep the search toolbar in place.
pub(super) fn reader_top() {
    #[cfg(target_arch = "wasm32")]
    if web_sys::window()
        .and_then(|w| w.match_media("(max-width:750px)").ok())
        .flatten()
        .is_some_and(|m| m.matches())
    {
        after_render(0.0);
    }
}
