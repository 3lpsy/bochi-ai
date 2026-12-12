use dioxus::prelude::*;

/// State colour, for states only: good, warn and bad match the console's state colours, and
/// neutral is an inactive state. Categories such as "Metered" use `Chip`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Bad,
    Neutral,
}

impl Tone {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Good => "badge good",
            Self::Warn => "badge warn",
            Self::Bad => "badge bad",
            Self::Neutral => "badge neutral",
        }
    }
}

#[component]
pub fn StatusBadge(tone: Tone, label: String) -> Element {
    rsx! {
        span { class: tone.class(), "{label}" }
    }
}

/// A neutral label for a category, such as a billing kind or an auth style.
#[component]
pub fn Chip(label: String) -> Element {
    rsx! {
        span { class: "chip", "{label}" }
    }
}

/// Shows up to `max` chips and folds the rest into "+N", with every value in the tooltip.
#[component]
pub fn Chips(
    items: Vec<String>,
    #[props(default = 3)] max: usize,
    #[props(default)] mono: bool,
) -> Element {
    if items.is_empty() {
        return rsx! { span { class: "muted", {bochi_ai_webui_format::EMPTY} } };
    }
    let hidden = items.len().saturating_sub(max);
    let all = items.join(", ");
    rsx! {
        span { class: "chips", title: "{all}",
            for item in items.iter().take(max) {
                span { key: "{item}", class: if mono { "chip mono" } else { "chip" }, "{item}" }
            }
            if hidden > 0 {
                span { class: "chip more", "+{hidden}" }
            }
        }
    }
}
