use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The users resource: list, create, detail and edit pages.
#[component]
pub fn Users(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::UserList {} },
        Page::New => rsx! { super::form::UserForm {} },
        Page::Detail(id) => rsx! { super::detail::UserDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::UserForm { key: "{id}", id } },
    }
}
