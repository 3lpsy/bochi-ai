use super::draft::{MappingDraft, OidcDraft, remap_mapping_errors};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Choice, EntityPicker, Select, TextInput};
use bochi_ai_wire_session::ConsoleRole;
use dioxus::prelude::*;

fn roles() -> Vec<Choice> {
    vec![
        Choice::new("member", "Member"),
        Choice::new("team_admin", "Team admin"),
        Choice::new("gateway_admin", "Gateway admin"),
    ]
}

fn role(value: &str) -> ConsoleRole {
    match value {
        "gateway_admin" => ConsoleRole::GatewayAdmin,
        "team_admin" => ConsoleRole::TeamAdmin,
        _ => ConsoleRole::Member,
    }
}

/// The group-to-role rules: group, role and, for members and team admins, their team.
#[component]
pub(crate) fn Mappings(
    form: Signal<OidcDraft>,
    errors: Signal<FieldErrors>,
    teams: Option<Vec<Choice>>,
    /// Why the team list could not load, shown in each row's picker.
    failed: Option<String>,
) -> Element {
    let mut next_id = use_signal(|| {
        form.peek()
            .mappings
            .iter()
            .map(|m| m.id)
            .max()
            .map_or(1, |id| id + 1)
    });
    let rows = form.read().mappings.clone();
    rsx! {
        div { class: "mapping-table", role: "table", aria_label: "Role mappings",
            if !rows.is_empty() {
                div { class: "mapping-row mapping-head", role: "row",
                    span { role: "columnheader", "OIDC group" }
                    span { role: "columnheader", "Role" }
                    span { role: "columnheader", "Team" }
                    span { class: "visually-hidden", role: "columnheader", "Remove" }
                }
            }
            for (index, rule) in rows.into_iter().enumerate() {
                MappingRow { key: "{rule.id}", index, rule, form, errors, teams: teams.clone(), failed: failed.clone() }
            }
        }
        if form.read().mappings.is_empty() {
            p { class: "field-help", "No group maps to a role yet, so OIDC sign-in grants nothing." }
        }
        button {
            r#type: "button",
            class: "button",
            onclick: move |_| {
                let id = *next_id.peek();
                next_id.set(id + 1);
                form.write().mappings.push(MappingDraft {
                    id,
                    group: String::new(),
                    role: ConsoleRole::Member,
                    team: String::new(),
                });
            },
            Icon { name: IconName::Plus }
            "Add mapping"
        }
    }
}

#[component]
fn MappingRow(
    index: usize,
    rule: MappingDraft,
    form: Signal<OidcDraft>,
    mut errors: Signal<FieldErrors>,
    teams: Option<Vec<Choice>>,
    failed: Option<String>,
) -> Element {
    let row_id = rule.id;
    let current_errors = errors.read();
    let group_error = current_errors
        .get(&format!("mappings.{index}.group"))
        .map(str::to_owned);
    let team_error = current_errors
        .get(&format!("mappings.{index}.team_id"))
        .map(str::to_owned);
    drop(current_errors);
    rsx! {
        div { class: "mapping-row", role: "row",
            div { role: "cell",
                TextInput { id: "mapping-group-{row_id}", value: rule.group.clone(), placeholder: "operators", invalid: group_error.is_some(),
                    oninput: move |v| if let Some(row) = form.write().mappings.iter_mut().find(|m| m.id == row_id) { row.group = v; },
                }
                if let Some(text) = group_error { p { class: "field-error", "{text}" } }
            }
            div { role: "cell",
                Select { id: "mapping-role-{row_id}", value: rule.role.to_string(), options: roles(),
                    onchange: move |v: String| if let Some(row) = form.write().mappings.iter_mut().find(|m| m.id == row_id) { row.role = role(&v); },
                }
            }
            div { role: "cell",
                if rule.role == ConsoleRole::GatewayAdmin {
                    span { class: "muted", "Every team" }
                } else {
                    EntityPicker { id: "mapping-team-{row_id}", value: rule.team.clone(), options: teams, error: failed, placeholder: "Search teams", invalid: team_error.is_some(),
                        onchange: move |v| if let Some(row) = form.write().mappings.iter_mut().find(|m| m.id == row_id) { row.team = v; },
                    }
                    if let Some(text) = team_error { p { class: "field-error", "{text}" } }
                }
            }
            div { role: "cell",
                button { r#type: "button", class: "icon-button", title: "Remove", aria_label: "Remove mapping {index}",
                    onclick: move |_| {
                        let removed = {
                            let mut draft = form.write();
                            draft.mappings.iter().position(|m| m.id == row_id).inspect(|&pos| {
                                draft.mappings.remove(pos);
                            })
                        };
                        if let Some(pos) = removed {
                            let updated = remap_mapping_errors(&errors.peek(), pos);
                            errors.set(updated);
                        }
                    },
                    Icon { name: IconName::Trash }
                }
            }
        }
    }
}
