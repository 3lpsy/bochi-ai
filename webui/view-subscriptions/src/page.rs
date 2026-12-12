use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The subscriptions resource: account cards, the connect wizard, detail and edit pages.
#[component]
pub fn Subscriptions(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::AccountList {} },
        Page::New => rsx! { super::wizard::Connect {} },
        Page::Detail(id) => rsx! { super::detail::AccountDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::edit::AccountEdit { key: "{id}", id } },
    }
}
