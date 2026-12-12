use bochi_ai_webui_paths::Page;
use dioxus::prelude::*;

/// The budgets resource: list, create, detail and edit pages.
#[component]
pub fn Budgets(page: Page) -> Element {
    match page {
        Page::List => rsx! { super::list::BudgetList {} },
        Page::New => rsx! { super::form::BudgetForm {} },
        Page::Detail(id) => rsx! { super::detail::BudgetDetail { key: "{id}", id } },
        Page::Edit(id) => rsx! { super::form::BudgetForm { key: "{id}", id } },
    }
}
