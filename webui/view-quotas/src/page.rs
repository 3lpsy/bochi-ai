use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The quota windows resource: a list of accounts and one account's windows.
#[component]
pub fn Quotas(page: Page) -> Element {
    match page {
        Page::Detail(id) => rsx! { super::detail::QuotaDetail { key: "{id}", id } },
        _ => rsx! { super::list::QuotaList {} },
    }
}
