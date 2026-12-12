use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The pools resource: list, create, detail and edit pages.
#[component]
pub fn Pools(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::PoolList {} },
        Page::New => rsx! { super::form::PoolForm {} },
        Page::Detail(id) => rsx! { super::detail::PoolDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::PoolForm { key: "{id}", id } },
    }
}
