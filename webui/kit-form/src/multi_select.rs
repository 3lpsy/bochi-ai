use super::{
    Choice,
    listbox::{LIMIT, Listbox, step},
    picker::status,
};
use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// Several choices shown as removable chips, with a search box to add more.
#[component]
pub fn MultiSelect(
    id: String,
    selected: Vec<String>,
    options: Option<Vec<Choice>>,
    onchange: EventHandler<Vec<String>>,
    #[props(default = "Add".to_string())] placeholder: String,
    #[props(default)] invalid: bool,
    /// Why the options could not load, shown in the box.
    #[props(default)]
    error: Option<String>,
    /// Shown when the list is empty, such as "Choose a team first".
    #[props(default)]
    empty: Option<String>,
) -> Element {
    let mut query = use_signal(String::new);
    let mut open = use_signal(|| false);
    let mut active = use_signal(|| None::<usize>);
    let all = options.clone().unwrap_or_default();
    let blocked = status(options.is_none(), all.is_empty(), error, empty);
    let label = |value: &str| {
        all.iter()
            .find(|choice| choice.value == value)
            .map_or_else(|| value.to_owned(), |choice| choice.label.clone())
    };
    let matches = all
        .iter()
        .filter(|choice| !selected.contains(&choice.value) && choice.is_match(&query.read()))
        .cloned()
        .collect::<Vec<_>>();
    let chips = selected
        .iter()
        .map(|value| (value.clone(), label(value)))
        .collect::<Vec<_>>();
    let picks = matches.clone();
    let selected_key = selected.clone();
    let keydown = move |event: KeyboardEvent| match event.key() {
        Key::ArrowDown | Key::ArrowUp => {
            event.prevent_default();
            open.set(true);
            active.set(step(
                active(),
                picks.len(),
                Some(LIMIT),
                event.key() == Key::ArrowDown,
            ));
        }
        Key::Enter => {
            // Never let Enter inside the search combobox submit an enclosing FormPage.
            event.prevent_default();
            let chosen = active()
                .or_else(|| (!query.read().is_empty()).then_some(0))
                .and_then(|at| picks.get(at))
                .cloned();
            if open()
                && let Some(choice) = chosen
            {
                query.set(String::new());
                active.set(None);
                let mut next = selected_key.clone();
                next.push(choice.value);
                onchange.call(next);
            }
        }
        Key::Escape if open() => {
            event.prevent_default();
            event.stop_propagation();
            active.set(None);
            open.set(false);
        }
        _ => {}
    };
    rsx! {
        div { class: "picker multi",
            div { class: "picker-input chips-input",
                for (value, text) in chips {
                    span { key: "{value}", class: "chip removable",
                        "{text}"
                        button {
                            r#type: "button",
                            aria_label: "Remove {text}",
                            onclick: {
                                let selected = selected.clone();
                                move |_| onchange.call(selected.iter().filter(|v| **v != value).cloned().collect())
                            },
                            Icon { name: IconName::Close, size: 12 }
                        }
                    }
                }
                input {
                    id: "{id}",
                    r#type: "text",
                    role: "combobox",
                    autocomplete: "off",
                    disabled: blocked.is_some(),
                    aria_expanded: "{open}",
                    aria_controls: "{id}-list",
                    aria_invalid: "{invalid}",
                    aria_describedby: "{id}-help {id}-error",
                    aria_activedescendant: active().filter(|_| open()).map(|at| format!("{id}-option-{at}")),
                    placeholder: blocked.clone().unwrap_or(placeholder),
                    value: "{query}",
                    onfocus: move |_| {
                        active.set(None);
                        open.set(true);
                    },
                    onblur: move |_| {
                        active.set(None);
                        open.set(false);
                    },
                    oninput: move |event| {
                        active.set(None);
                        query.set(event.value());
                        open.set(true);
                    },
                    onkeydown: keydown,
                }
            }
            if open() {
                Listbox {
                    id: id.clone(),
                    options: matches,
                    active: active(),
                    onpick: {
                        let selected = selected.clone();
                        move |choice: Choice| {
                            query.set(String::new());
                            active.set(None);
                            let mut next = selected.clone();
                            next.push(choice.value);
                            onchange.call(next);
                        }
                    },
                }
            }
        }
    }
}
