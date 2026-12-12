use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The models resource: list, create, detail and edit pages.
#[component]
pub fn Models(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::ModelList {} },
        Page::New => rsx! { super::form::ModelForm {} },
        Page::Detail(id) => rsx! { super::detail::ModelDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::ModelForm { key: "{id}", id } },
    }
}
