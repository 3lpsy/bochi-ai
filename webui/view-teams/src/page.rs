use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The teams resource: list, create, detail and edit pages.
#[component]
pub fn Teams(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::TeamList {} },
        Page::New => rsx! { super::form::TeamForm {} },
        Page::Detail(id) => rsx! { super::detail::TeamDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::TeamForm { key: "{id}", id } },
    }
}
