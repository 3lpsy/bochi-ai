use bochi_ai_webui_format::label;
use bochi_ai_webui_kit_core::{Chips, Id, PageHeader, use_toaster};
use bochi_ai_wire_session::{ConsoleRole, ConsoleSessionData};
use dioxus::prelude::*;

/// What a member or team admin sees: their role, team and model grants, and team spend for admins.
#[component]
pub(crate) fn MyAccess(user: ConsoleSessionData) -> Element {
    let toaster = use_toaster();
    let models = user.models.iter().cloned().collect::<Vec<_>>();
    rsx! {
        main { class: "member",
            header { class: "member-bar",
                img { src: "/brand.svg", width: 28, height: 28, alt: "" }
                strong { "bochi ai" }
                button {
                    class: "button",
                    r#type: "button",
                    onclick: move |_| async move {
                        if let Err(message) = super::session_menu::sign_out().await {
                            toaster.error(message);
                        }
                    },
                    "Sign out"
                }
            }
            PageHeader {
                title: "My access",
                subtitle: "What this account may use through the gateway. Ask a gateway admin for more.",
            }
            dl { class: "facts-row",
                div {
                    dt { "Account" }
                    dd { Id { value: user.user_id.clone(), head: 16 } }
                }
                div {
                    dt { "Role" }
                    dd { {label(&user.role.to_string())} }
                }
                div {
                    dt { "Team" }
                    dd {
                        match &user.team_id {
                            Some(team) => rsx! { Id { value: team.clone() } },
                            None => rsx! { span { class: "muted", "No team" } },
                        }
                    }
                }
                div {
                    dt { "Models" }
                    dd { Chips { items: models, max: 6, mono: true } }
                }
            }
            if user.role == ConsoleRole::TeamAdmin {
                super::team_spend::TeamSpend {}
            }
        }
    }
}
