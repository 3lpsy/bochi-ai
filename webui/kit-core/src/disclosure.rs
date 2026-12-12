use crate::{Icon, IconName};
use dioxus::prelude::*;

/// A titled section that opens in place, such as Advanced settings or a reference footer.
/// It keeps `details` for keyboard and find-in-page, but draws the kit chevron, never the browser's triangle.
#[component]
pub fn Disclosure(
    title: String,
    /// A muted line beside the title, such as "Optional".
    note: Option<String>,
    #[props(default)] open: bool,
    /// A page class beside `disclosure`, such as "advanced".
    class: Option<String>,
    children: Element,
) -> Element {
    let class = class.map_or_else(|| "disclosure".to_owned(), |c| format!("disclosure {c}"));
    rsx! {
        details { class, open,
            summary {
                Icon { name: IconName::ChevronRight }
                span { "{title}" }
                if let Some(note) = note {
                    span { class: "muted", "{note}" }
                }
            }
            div { class: "disclosure-body", {children} }
        }
    }
}
