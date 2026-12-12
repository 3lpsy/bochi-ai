use dioxus::prelude::*;

/// Sets the browser tab title to "<text> · Bochi". Dioxus's `Title` sets it through eval, which the CSP refuses.
#[component]
pub fn PageTitle(text: String) -> Element {
    use_effect(use_reactive!(|text| {
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            document.set_title(&format!("{text} · Bochi"));
        }
    }));
    rsx! {}
}
