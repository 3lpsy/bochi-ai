use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::html::{FileData, HasFileData};
use dioxus::prelude::*;

/// A drop zone that also opens the file chooser, so the browser's "Choose File" chrome never shows.
/// `onfile` gets the first file dropped or chosen; the caller checks its size and contents.
#[component]
pub fn FileDrop(
    id: String,
    /// The chooser's filter, such as "application/json,.json".
    accept: String,
    /// What fits, such as "JSON, up to 256 KiB".
    hint: String,
    onfile: EventHandler<FileData>,
    #[props(default)] disabled: bool,
    #[props(default)] invalid: bool,
) -> Element {
    let mut over = use_signal(|| false);
    let mut chosen = use_signal(|| None::<String>);
    let mut take = move |file: Option<FileData>| {
        if let Some(file) = file.filter(|_| !disabled) {
            chosen.set(Some(file.name()));
            onfile.call(file);
        }
    };
    let class = match (over(), invalid) {
        (true, _) => "file-drop over",
        (false, true) => "file-drop invalid",
        (false, false) => "file-drop",
    };
    rsx! {
        label { class, r#for: "{id}",
            ondragover: move |event| {
                event.prevent_default();
                over.set(true);
            },
            ondragleave: move |_| over.set(false),
            ondrop: move |event| {
                event.prevent_default();
                over.set(false);
                take(event.files().into_iter().next());
            },
            Icon { name: IconName::Upload }
            span { class: "file-drop-title",
                if let Some(name) = chosen() { "{name}" } else { "Drop a file here or " span { class: "file-drop-browse", "browse" } }
            }
            span { class: "muted", "{hint}" }
            input {
                id: "{id}",
                class: "visually-hidden",
                r#type: "file",
                accept,
                disabled,
                aria_invalid: "{invalid}",
                aria_describedby: "{id}-help {id}-error",
                onchange: move |event| take(event.files().into_iter().next()),
            }
        }
    }
}
