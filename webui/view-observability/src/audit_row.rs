use bochi_ai_webui_format::{EMPTY, label};
use bochi_ai_webui_kit_core::{Icon, IconName, Id, StatusBadge, Time, Tone};
use bochi_ai_webui_kit_table::{Column, TableRow};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_audit::AuditEventData;
use chrono::{DateTime, Utc};
use dioxus::prelude::*;

/// One audit event, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AuditRow {
    pub id: i64,
    pub at: Option<DateTime<Utc>>,
    pub actor: String,
    pub action: String,
    pub resource: Option<String>,
    pub target: Option<String>,
    pub route: String,
    pub status: Option<u16>,
}

impl TableRow for AuditRow {
    fn key(&self) -> String {
        self.id.to_string()
    }
}

impl From<AuditEventData> for AuditRow {
    fn from(e: AuditEventData) -> Self {
        Self {
            id: e.id,
            at: DateTime::parse_from_rfc3339(&e.occurred_at)
                .ok()
                .map(|t| t.to_utc()),
            action: action_label(&e.event, e.resource.as_deref()),
            actor: e.actor,
            resource: e.resource,
            target: e.resource_id,
            route: format!("{} {}", e.method, e.route),
            status: e.status,
        }
    }
}

/// The audited record kind in words: the console's own name where it has a page.
pub(crate) fn resource_noun(kind: &str) -> String {
    match kind {
        "settings" => "gateway settings".into(),
        "request_captures" => "request capture".into(),
        "oidc" => "OIDC sign-in".into(),
        _ => kind
            .parse::<Resource>()
            .map(|r| r.singular().to_owned())
            .unwrap_or_else(|_| label(kind).to_lowercase()),
    }
}

/// "Created virtual key", "Credential updated on provider" or "Request finished".
pub(crate) fn action_label(event: &str, resource: Option<&str>) -> String {
    let noun = resource.map(resource_noun);
    match (event, noun) {
        ("inspect", _) => "Inspect capture".into(),
        ("restore", _) => "Restore capture".into(),
        ("started", _) => "Request started".into(),
        ("finished", _) => "Request finished".into(),
        (verb @ ("created" | "updated" | "deleted"), Some(noun)) => {
            format!("{} {noun}", label(verb))
        }
        (other, Some(noun)) => format!("{} on {noun}", label(other)),
        (other, None) => label(other),
    }
}

pub(crate) fn columns() -> Vec<Column<AuditRow>> {
    vec![
        Column::new("time", "Time", |r: &AuditRow| rsx! { Time { at: r.at } }),
        Column::new(
            "actor",
            "Administrator",
            |r: &AuditRow| rsx! { "{r.actor}" },
        ),
        Column::new(
            "action",
            "Action",
            |r: &AuditRow| rsx! { span { class: "row-name", "{r.action}" } },
        ),
        Column::new("target", "Target", target).low(),
        Column::new("status", "Result", status),
        Column::new("open", "", open).end(),
    ]
}

fn target(row: &AuditRow) -> Element {
    match &row.target {
        Some(id) => rsx! { Id { value: id.clone() } },
        None => rsx! { code { class: "mono-cell muted", "{row.route}" } },
    }
}

/// The outcome in words; the HTTP status stays in the tooltip.
fn status(row: &AuditRow) -> Element {
    let (tone, label) = match row.status {
        Some(code) if code < 400 => (Tone::Good, "Succeeded"),
        Some(code) if code < 500 => (Tone::Warn, "Refused"),
        Some(_) => (Tone::Bad, "Failed"),
        None if row.resource.as_deref() == Some("request_captures") => (Tone::Neutral, "Requested"),
        None if row.resource.is_some() => (Tone::Neutral, "Saved"),
        None => return rsx! { span { class: "muted", "{EMPTY}" } },
    };
    let title = row.status.map(|code| format!("HTTP {code}"));
    rsx! { span { title, StatusBadge { tone, label } } }
}

/// A link to the changed record's page, in its own column so the chevrons line up.
fn open(row: &AuditRow) -> Element {
    let page = row
        .resource
        .as_deref()
        .and_then(|k| k.parse::<Resource>().ok());
    match (&row.target, page) {
        (Some(id), Some(resource)) => rsx! {
            Link { class: "icon-button", to: resource.detail(id), title: "Open", aria_label: "Open {id}",
                Icon { name: IconName::ChevronRight }
            }
        },
        _ => rsx! {},
    }
}

#[cfg(test)]
mod tests {
    use super::action_label;

    #[test]
    fn actions_read_as_sentences() {
        assert_eq!(action_label("created", Some("keys")), "Created virtual key");
        assert_eq!(action_label("updated", Some("teams")), "Updated team");
        assert_eq!(
            action_label("deleted", Some("settings")),
            "Deleted gateway settings"
        );
        assert_eq!(
            action_label("credential_updated", Some("providers")),
            "Credential updated on provider"
        );
        assert_eq!(action_label("finished", None), "Request finished");
        assert_eq!(action_label("started", None), "Request started");
    }
}
