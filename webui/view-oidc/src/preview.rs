use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_client_session::mapping_preview;
use bochi_ai_webui_format::label;
use bochi_ai_webui_kit_core::{StatusBadge, Tone};
use bochi_ai_webui_kit_form::{Field, TextInput};
use bochi_ai_wire_session::{OidcMappingPreviewData, OidcMappingPreviewRequestData};
use dioxus::prelude::*;

/// Shows which saved mapping a set of groups would match, without signing anyone in.
#[component]
pub(crate) fn MappingPreview() -> Element {
    let mut groups = use_signal(String::new);
    let mut verdict = use_signal(|| None::<Result<OidcMappingPreviewData, String>>);
    let mut busy = use_signal(|| false);
    // The result names the team; a failed read falls back to its ID.
    let teams = use_resource(lookups::teams);
    let team_name = move |id: String| {
        teams
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|all| all.iter().find(|t| t.id == id).map(|t| t.data.name.clone()))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(id)
    };
    let run = move |event: FormEvent| async move {
        event.prevent_default();
        if *busy.peek() {
            return;
        }
        busy.set(true);
        let groups = groups()
            .split(',')
            .map(str::trim)
            .filter(|g| !g.is_empty())
            .map(str::to_owned)
            .collect();
        let input = OidcMappingPreviewRequestData {
            groups,
            user_id: None,
        };
        verdict.set(Some(
            mapping_preview(&input).await.map_err(|e| e.to_string()),
        ));
        busy.set(false);
    };
    rsx! {
        section { class: "panel preview-panel",
            h2 { "Test sign-in" }
            p { class: "field-help", "Check which saved mapping a user's groups would match." }
            form { class: "preview-form", onsubmit: run,
                Field { label: "Groups", id: "preview-groups", help: "Comma separated, as the identity provider sends them.",
                    TextInput { id: "preview-groups", value: groups(), placeholder: "operators, search-team",
                        oninput: move |v| { groups.set(v); verdict.set(None); },
                    }
                }
                button { r#type: "submit", class: "button", disabled: busy(), "Test groups" }
            }
            match verdict() {
                None => rsx! {},
                Some(Err(message)) => rsx! { p { class: "field-error", role: "alert", "{message}" } },
                Some(Ok(result)) => match (result.matched, result.group, result.role) {
                    (true, Some(group), Some(role)) => rsx! {
                        p { class: "preview-result", role: "status",
                            StatusBadge { tone: Tone::Good, label: "Match" }
                            span {
                                "{group} signs in as {label(&role.to_string())}"
                                if let Some(team) = result.team_id.map(team_name) { " in {team}" }
                            }
                        }
                    },
                    _ => rsx! {
                        p { class: "preview-result", role: "status",
                            StatusBadge { tone: Tone::Warn, label: "No match" }
                            span { "These groups would be refused." }
                        }
                    },
                },
            }
        }
    }
}
