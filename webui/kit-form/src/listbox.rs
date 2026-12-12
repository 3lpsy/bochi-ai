use super::Choice;
use dioxus::prelude::*;

/// The option list under a dropdown or picker. Options use mousedown so the trigger keeps focus
/// until a pick. `active` is the option the arrow keys point at.
#[component]
pub(crate) fn Listbox(
    id: String,
    options: Vec<Choice>,
    onpick: EventHandler<Choice>,
    #[props(default)] active: Option<usize>,
    #[props(default)] selected: String,
    #[props(default = Some(LIMIT))] limit: Option<usize>,
) -> Element {
    let take_n = limit.unwrap_or(options.len());
    rsx! {
        ul { class: "listbox", id: "{id}-list", role: "listbox",
            if options.is_empty() {
                li { class: "listbox-empty", "No matches" }
            }
            for (index, choice) in options.into_iter().take(take_n).enumerate() {
                li {
                    key: "{choice.value}",
                    id: "{id}-option-{index}",
                    role: "option",
                    class: if active == Some(index) { "active" } else { "" },
                    aria_selected: "{choice.value == selected}",
                    onmousedown: {
                        let choice = choice.clone();
                        move |event: MouseEvent| {
                            event.prevent_default();
                            onpick.call(choice.clone());
                        }
                    },
                    span { "{choice.label}" }
                    if let Some(hint) = &choice.hint {
                        code { "{hint}" }
                    }
                }
            }
        }
    }
}

/// A searchable picker shows at most this many options; non-searchable selects pass `limit: None`.
pub(crate) const LIMIT: usize = 50;

/// Where the arrow keys move the active option, wrapping at both ends.
pub(crate) fn step(
    active: Option<usize>,
    len: usize,
    limit: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let len = limit.map_or(len, |cap| len.min(cap));
    if len == 0 {
        return None;
    }
    Some(match (active, forward) {
        (None, true) => 0,
        (None, false) => len - 1,
        (Some(at), true) => (at + 1) % len,
        (Some(at), false) => (at + len - 1) % len,
    })
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, step};

    #[test]
    fn arrows_wrap_and_skip_empty_lists() {
        assert_eq!(step(None, 3, Some(LIMIT), true), Some(0));
        assert_eq!(step(Some(2), 3, Some(LIMIT), true), Some(0));
        assert_eq!(step(Some(0), 3, Some(LIMIT), false), Some(2));
        assert_eq!(step(None, 0, Some(LIMIT), true), None);
        assert_eq!(step(None, 75, Some(LIMIT), false), Some(49));
        assert_eq!(step(None, 75, None, false), Some(74));
        assert_eq!(step(Some(55), 75, None, true), Some(56));
    }
}
