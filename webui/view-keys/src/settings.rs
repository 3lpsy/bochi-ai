use super::row::model_labels;
use bochi_ai_webui_format::{EMPTY, absolute_time, money, or_empty};
use bochi_ai_webui_kit_core::Chips;
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_keys::native::VirtualKeyData;
use dioxus::prelude::*;

/// The settings tab: what the key form edits, read-only.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeySettings {
    id: String,
    alias: String,
    team: String,
    owner: Option<String>,
    models: Vec<String>,
    limit: String,
    /// The budget policy's ID and name.
    budget: Option<(String, String)>,
    expires: String,
    editable: bool,
}

impl KeySettings {
    pub(crate) fn new(
        key: &VirtualKeyData,
        team: String,
        budget: Option<(String, String)>,
    ) -> Self {
        Self {
            id: key.key_id.clone(),
            alias: key.key_alias.clone(),
            team,
            owner: key.user_id.clone(),
            models: model_labels(&key.models),
            limit: key
                .max_budget_micros
                .map_or_else(|| "No limit".into(), money),
            budget,
            expires: key.expires_at.map_or_else(|| "Never".into(), absolute_time),
            editable: !key.revoked,
        }
    }
}

#[component]
pub(crate) fn Settings(settings: KeySettings) -> Element {
    rsx! {
        dl { class: "settings-list",
            div { dt { "Alias" } dd { "{settings.alias}" } }
            div { dt { "Team" } dd { "{settings.team}" } }
            div { dt { "Owner" } dd { {or_empty(settings.owner.as_deref())} } }
            div { dt { "Models" } dd { Chips { items: settings.models.clone(), max: 20, mono: true } } }
            div { dt { "Monthly limit" } dd { "{settings.limit}" } }
            div { dt { "Budget" } dd {
                match settings.budget.clone() {
                    Some((id, name)) => rsx! { Link { to: Resource::Budgets.detail(&id), "{name}" } },
                    None => rsx! { "{EMPTY}" },
                }
            } }
            div { dt { "Expires" } dd { "{settings.expires}" } }
        }
        if settings.editable {
            Link { class: "button", to: Resource::Keys.edit(&settings.id), "Edit settings" }
        }
    }
}
