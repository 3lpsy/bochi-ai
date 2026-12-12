use super::{
    Choice,
    listbox::{LIMIT, Listbox, step},
};
use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// What the picker's box says in place of its placeholder: the load failure, loading, or an
/// empty list. `None` when the list is ready to pick from.
pub(crate) fn status(
    loading: bool,
    empty: bool,
    error: Option<String>,
    nothing: Option<String>,
) -> Option<String> {
    match (error, loading, empty) {
        (Some(error), _, _) => Some(error),
        (None, true, _) => Some("Loading…".into()),
        (None, false, true) => Some(nothing.unwrap_or_else(|| "No options".into())),
        _ => None,
    }
}

/// "Could not load teams." for a lookup that failed, else `None`.
pub fn lookup_error<T, E>(read: Option<&Result<T, E>>, what: &str) -> Option<String> {
    read.and_then(|r| r.as_ref().err())
        .map(|_| format!("Could not load {what}."))
}

/// A searchable single choice among records, showing names with IDs as hints.
/// `options: None` means the list is still loading; `error` says it failed instead.
#[component]
pub fn EntityPicker(
    id: String,
    value: String,
    options: Option<Vec<Choice>>,
    onchange: EventHandler<String>,
    #[props(default = "Search".to_string())] placeholder: String,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
    /// Adds a "None" entry that clears the value.
    #[props(default)]
    clearable: bool,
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
    let blocked = status(
        options.is_none(),
        all.is_empty() && value.is_empty(),
        error,
        empty,
    );
    let current = all.iter().find(|choice| choice.value == value).cloned();
    let shown = if open() {
        query()
    } else {
        current
            .as_ref()
            .map(|choice| choice.label.clone())
            .unwrap_or_else(|| value.clone())
    };
    let mut matches = all
        .iter()
        .filter(|choice| choice.is_match(&query.read()))
        .cloned()
        .collect::<Vec<_>>();
    if clearable && !value.is_empty() {
        matches.insert(0, Choice::new("", "None"));
    }
    let picks = matches.clone();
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
        Key::Enter if open() => {
            event.prevent_default();
            if let Some(choice) = active().and_then(|at| picks.get(at)).cloned() {
                open.set(false);
                onchange.call(choice.value);
            }
        }
        Key::Escape if open() => {
            event.prevent_default();
            event.stop_propagation();
            open.set(false);
        }
        _ => {}
    };
    rsx! {
        div { class: "picker",
            div { class: "picker-input",
                input {
                    id: "{id}",
                    class: "control",
                    r#type: "text",
                    role: "combobox",
                    autocomplete: "off",
                    disabled: disabled || blocked.is_some(),
                    aria_expanded: "{open}",
                    aria_controls: "{id}-list",
                    aria_invalid: "{invalid}",
                    aria_describedby: "{id}-help {id}-error",
                    placeholder: blocked.clone().unwrap_or(placeholder),
                    value: "{shown}",
                    aria_activedescendant: active().filter(|_| open()).map(|at| format!("{id}-option-{at}")),
                    onfocus: move |_| {
                        query.set(String::new());
                        active.set(None);
                        open.set(true);
                    },
                    onblur: move |_| open.set(false),
                    oninput: move |event| {
                        active.set(None);
                        query.set(event.value());
                        open.set(true);
                    },
                    onkeydown: keydown,
                }
                Icon { name: IconName::ChevronDown }
            }
            if open() {
                Listbox {
                    id: id.clone(),
                    options: matches,
                    active: active(),
                    selected: value.clone(),
                    onpick: move |choice: Choice| {
                        open.set(false);
                        onchange.call(choice.value);
                    },
                }
            }
            if let Some(hint) = current.and_then(|choice| choice.hint) {
                code { class: "picker-hint", "{hint}" }
            }
        }
    }
}
