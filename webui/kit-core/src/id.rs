use super::{Icon, IconName, copy_text, use_toaster};
use dioxus::prelude::*;

/// Splits off the last `tail` characters, which stay visible when the rest is cut.
fn split_tail(value: &str, tail: usize) -> (&str, &str) {
    let count = value.chars().count();
    if count <= tail * 2 {
        return (value, "");
    }
    let at = value
        .char_indices()
        .nth(count - tail)
        .map_or(value.len(), |(index, _)| index);
    value.split_at(at)
}

/// A mono identifier with the full value on hover and a copy button. It shows whole up to
/// `head + tail + 1` characters; past that width CSS cuts the middle and keeps the last `tail`.
#[component]
pub fn Id(
    value: String,
    #[props(default = 16)] head: usize,
    #[props(default = 6)] tail: usize,
    #[props(default = true)] copy: bool,
) -> Element {
    let toaster = use_toaster();
    let (start, end) = split_tail(&value, tail);
    let (start, end) = (start.to_owned(), end.to_owned());
    let width = head + tail + 1;
    let full = value.clone();
    rsx! {
        span { class: "id",
            code { title: "{value}", style: "max-width:{width}ch",
                span { class: "id-head", "{start}" }
                if !end.is_empty() {
                    span { class: "id-tail", "{end}" }
                }
            }
            if copy {
                button {
                    class: "icon-button copy",
                    r#type: "button",
                    title: "Copy",
                    aria_label: "Copy {value}",
                    onclick: move |event| {
                        event.stop_propagation();
                        let full = full.clone();
                        async move {
                            if copy_text(&full).await {
                                toaster.success("Copied to clipboard");
                            } else {
                                toaster.error("The browser blocked the clipboard. Select the value and copy it.");
                            }
                        }
                    },
                    Icon { name: IconName::Copy, size: 14 }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split_tail;

    #[test]
    fn the_tail_splits_off_only_long_values() {
        assert_eq!(split_tail("vk-3f9a8c21e0d4", 4), ("vk-3f9a8c21", "e0d4"));
        assert_eq!(split_tail("research", 4), ("research", ""));
        assert_eq!(split_tail("é-é-é-é-é", 2), ("é-é-é-é", "-é"));
    }
}
