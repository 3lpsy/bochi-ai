use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The virtual keys resource: list, create, detail and edit pages.
#[component]
pub fn Keys(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::KeyList {} },
        Page::New => rsx! { super::form::KeyForm {} },
        Page::Detail(id) => rsx! { super::detail::KeyDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::KeyForm { key: "{id}", id } },
    }
}
