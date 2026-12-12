use bochi_ai_webui_client::FieldErrors;
use dioxus::prelude::*;

/// The message for one wire field, if the last check flagged it.
pub(crate) fn error(errors: Signal<FieldErrors>, field: &str) -> Option<String> {
    errors.read().get(field).map(str::to_owned)
}
