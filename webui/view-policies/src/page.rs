use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The policies resource: list, create, detail and edit pages.
#[component]
pub fn Policies(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::PolicyList {} },
        Page::New => rsx! { super::form::PolicyForm {} },
        Page::Detail(id) => rsx! { super::detail::PolicyDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::PolicyForm { key: "{id}", id } },
    }
}
