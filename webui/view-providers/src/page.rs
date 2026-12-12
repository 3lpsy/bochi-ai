use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The providers resource: list, create (catalog first), detail and edit pages.
#[component]
pub fn Providers(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::ProviderList {} },
        Page::New => rsx! { super::new::ProviderNew {} },
        Page::Detail(id) => rsx! { super::detail::ProviderDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::ProviderEdit { key: "{id}", id } },
    }
}
