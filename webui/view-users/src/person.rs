use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_kit_core::Tone;
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_directory::native::UserData;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_session::ConsoleRole;
use std::collections::BTreeMap;

/// What one user row and the detail header show.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Person {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub email: Option<String>,
    pub role: ConsoleRole,
    pub team: Option<(String, String)>,
    pub disabled: bool,
    pub last_sign_in_at: Option<chrono::DateTime<chrono::Utc>>,
}
impl TableRow for Person {
    fn key(&self) -> String {
        self.id.clone()
    }
}
impl Person {
    pub(crate) fn new(record: RecordData<UserData>, teams: &BTreeMap<String, String>) -> Self {
        let user = record.data;
        let email = user.email.filter(|e| !e.trim().is_empty());
        let name = user
            .name
            .filter(|n| !n.trim().is_empty())
            .or_else(|| email.clone())
            .unwrap_or_else(|| record.id.clone());
        Self {
            team: user.team_id.map(|id| {
                let shown = teams.get(&id).cloned().unwrap_or_else(|| id.clone());
                (id, shown)
            }),
            email: email.filter(|e| *e != name),
            id: record.id,
            version: record.version,
            name,
            role: user.role,
            disabled: user.disabled,
            last_sign_in_at: user.last_sign_in_at,
        }
    }
}

pub(crate) const fn role_label(role: &ConsoleRole) -> &'static str {
    match role {
        ConsoleRole::Member => "Member",
        ConsoleRole::TeamAdmin => "Team admin",
        ConsoleRole::GatewayAdmin => "Gateway admin",
    }
}
pub(crate) const fn status(disabled: bool) -> (Tone, &'static str) {
    if disabled {
        (Tone::Neutral, "Disabled")
    } else {
        (Tone::Good, "Active")
    }
}

/// Team ID to name.
pub(crate) async fn team_names() -> Result<BTreeMap<String, String>, ApiError> {
    Ok(lookups::teams()
        .await?
        .into_iter()
        .map(|t| {
            let name = if t.data.name.trim().is_empty() {
                t.id.clone()
            } else {
                t.data.name
            };
            (t.id, name)
        })
        .collect())
}
