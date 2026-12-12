use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// "1–50 of 112" with previous and next. Hidden when everything fits on one page.
#[component]
pub fn Pager(page: usize, page_size: usize, total: u64, onpage: EventHandler<usize>) -> Element {
    let pages = total.div_ceil(page_size.max(1) as u64).max(1) as usize;
    if pages <= 1 {
        return rsx! {};
    }
    let page = page.clamp(1, pages);
    let first = (page - 1).saturating_mul(page_size).saturating_add(1);
    let last = page.saturating_mul(page_size).min(total as usize);
    rsx! {
        nav { class: "pager", aria_label: "Pages",
            span { "{first}–{last} of {total}" }
            button {
                class: "icon-button",
                r#type: "button",
                aria_label: "Previous page",
                disabled: page <= 1,
                onclick: move |_| onpage.call(page - 1),
                span { class: "flip", Icon { name: IconName::ChevronRight } }
            }
            button {
                class: "icon-button",
                r#type: "button",
                aria_label: "Next page",
                disabled: page >= pages,
                onclick: move |_| onpage.call(page + 1),
                Icon { name: IconName::ChevronRight }
            }
        }
    }
}
