use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Choice, EntityPicker, Field, Select};
use bochi_ai_webui_kit_overlay::Modal;
use dioxus::prelude::*;

/// The "Add member" dialog: a person without a team and their role. `onadd` gets (user, role).
#[component]
pub(crate) fn AddMember(
    team: String,
    candidates: Vec<Choice>,
    roles: Vec<Choice>,
    busy: bool,
    onadd: EventHandler<(String, String)>,
    onclose: EventHandler<()>,
) -> Element {
    let mut picked = use_signal(String::new);
    let mut role = use_signal(|| "member".to_string());
    let empty = candidates.is_empty();
    let submit = move |_| {
        let user = picked();
        if !user.is_empty() {
            onadd.call((user, role()));
        }
    };
    rsx! {
        Modal {
            title: "Add a member to {team}",
            onclose,
            actions: rsx! {
                button { class: "button", r#type: "button", onclick: move |_| onclose.call(()), "Cancel" }
                button { class: "button primary", r#type: "button", disabled: busy || picked.read().is_empty(), onclick: submit,
                    Icon { name: IconName::Plus } "Add member"
                }
            },
            Field { label: "Person", id: "member-pick",
                help: if empty { "Everyone already belongs to a team. A person can be in one team." } else { "A person belongs to one team, so people in another team are not listed." },
                EntityPicker { id: "member-pick", value: picked(), placeholder: "Search by name or email", options: Some(candidates), onchange: move |v| picked.set(v) }
            }
            Field { label: "Role", id: "member-role", help: "Team admins manage the team's keys.",
                Select { id: "member-role", value: role(), options: roles, onchange: move |v| role.set(v) }
            }
        }
    }
}
