use super::{Choice, listbox::Listbox, listbox::step};
use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// The console's one dropdown, for short fixed lists in forms and filter bars alike. The
/// placeholder is a first option that clears the value. Use `EntityPicker` when a list needs search.
#[component]
pub fn Select(
    id: String,
    value: String,
    options: Vec<Choice>,
    onchange: EventHandler<String>,
    placeholder: Option<String>,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
    /// The filter-bar size, which shows the placeholder as plain text, such as "All teams".
    #[props(default)]
    compact: bool,
    /// For a dropdown without a visible label, such as a filter.
    aria_label: Option<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut active = use_signal(|| None::<usize>);
    let mut all = options;
    if let Some(text) = &placeholder {
        all.insert(0, Choice::new("", text.clone()));
    }
    let current = all.iter().find(|choice| choice.value == value).cloned();
    let empty = current
        .as_ref()
        .is_none_or(|choice| choice.value.is_empty());
    let shown = current.map_or_else(|| value.clone(), |choice| choice.label);
    let count = all.len();
    let picks = all.clone();
    let mut pick = move |choice: Choice| {
        open.set(false);
        onchange.call(choice.value);
    };
    let keydown = move |event: KeyboardEvent| {
        let key = event.key();
        let forward = match key {
            Key::ArrowDown => Some(true),
            Key::ArrowUp => Some(false),
            _ => None,
        };
        if let Some(forward) = forward {
            event.prevent_default();
            open.set(true);
            active.set(step(active(), count, None, forward));
        } else if key == Key::Escape && open() {
            event.prevent_default();
            event.stop_propagation();
            open.set(false);
        } else if key == Key::Enter && open() {
            event.prevent_default();
            if let Some(choice) = active().and_then(|at| picks.get(at)).cloned() {
                pick(choice);
            }
        }
    };
    let trigger = match (compact, empty && !compact) {
        (true, _) => "control select-trigger compact",
        (false, true) => "control select-trigger placeholder",
        (false, false) => "control select-trigger",
    };
    rsx! {
        div { class: if compact { "select compact" } else { "select" },
            button {
                id: "{id}",
                class: trigger,
                r#type: "button",
                disabled,
                aria_haspopup: "listbox",
                aria_expanded: "{open}",
                aria_controls: "{id}-list",
                aria_invalid: "{invalid}",
                aria_label,
                aria_describedby: "{id}-help {id}-error",
                aria_activedescendant: active().filter(|_| open()).map(|at| format!("{id}-option-{at}")),
                onclick: move |_| {
                    let next = !open();
                    open.set(next);
                    active.set(None);
                },
                onblur: move |_| open.set(false),
                onkeydown: keydown,
                span { class: "select-value", "{shown}" }
                Icon { name: IconName::ChevronDown }
            }
            if open() {
                Listbox {
                    id: id.clone(),
                    options: all,
                    active: active(),
                    selected: value.clone(),
                    limit: None,
                    onpick: move |choice: Choice| pick(choice),
                }
            }
        }
    }
}
