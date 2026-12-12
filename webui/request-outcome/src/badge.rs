use bochi_ai_webui_kit_core::{StatusBadge, Tone};
use dioxus::prelude::*;

/// The badge for a request: the recorded outcome, else a label from the HTTP status.
pub fn badge(outcome: Option<&str>, status: Option<i64>) -> (Tone, String) {
    match (outcome, status) {
        (Some("Succeeded"), _) => (Tone::Good, "Succeeded".into()),
        (Some("Interrupted"), _) => (Tone::Warn, "Interrupted".into()),
        (Some(other), _) => (Tone::Bad, other.into()),
        (None, Some(code)) if code < 400 => (Tone::Good, "Succeeded".into()),
        (None, Some(_)) => (Tone::Bad, "Failed".into()),
        (None, None) => (Tone::Neutral, "In progress".into()),
    }
}

/// The outcome badge for a request row or detail.
#[component]
pub fn OutcomeBadge(outcome: Option<String>, status: Option<i64>) -> Element {
    let (tone, label) = badge(outcome.as_deref(), status);
    rsx! { StatusBadge { tone, label } }
}

#[cfg(test)]
mod tests {
    use super::badge;
    use bochi_ai_webui_kit_core::Tone;

    #[test]
    fn a_missing_outcome_falls_back_to_the_http_status() {
        assert_eq!(badge(None, Some(200)), (Tone::Good, "Succeeded".into()));
        assert_eq!(badge(None, Some(502)), (Tone::Bad, "Failed".into()));
        assert_eq!(badge(None, None), (Tone::Neutral, "In progress".into()));
        assert_eq!(
            badge(Some("Rate limited"), Some(200)),
            (Tone::Bad, "Rate limited".into())
        );
    }
}
