use super::lookups::person;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::memberships;
use bochi_ai_webui_kit_core::{EmptyState, ErrorState, Icon, IconName, Id, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{Choice, Select};
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::{
    MembershipChangeData, MembershipRole, MembershipVersions, TeamRowData, UserData,
};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_session::ConsoleRole;
use dioxus::prelude::*;

type User = RecordData<UserData>;

/// The members table: add people in a dialog, change a role in place, remove with a confirm.
#[component]
pub(crate) fn Members(team: RecordData<TeamRowData>, onchange: EventHandler<()>) -> Element {
    let toaster = use_toaster();
    let mut users = use_resource(super::lookups::users);
    let mut adding = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut removing = use_signal(|| None::<(String, String)>);
    let read = users.read();
    let everyone = match &*read {
        None => return rsx! { Skeleton {} Skeleton { width: "60%" } },
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| users.restart() } };
        }
        Some(Ok(list)) => list.clone(),
    };
    let members = &team.data.team.members;
    // A user belongs to one team, so only people without a team can join.
    let candidates = everyone
        .iter()
        .filter(|u| !u.data.disabled && u.data.team_id.is_none())
        .map(|u| {
            let (label, email) = person(u);
            Choice::new(u.id.clone(), label).hint(email.unwrap_or_else(|| u.id.clone()))
        })
        .collect::<Vec<_>>();
    let version_of = move |user_id: &str| {
        users
            .peek()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|list| list.iter().find(|u| u.id == user_id).map(|u| u.version))
    };
    let team_id = use_signal(|| team.id.clone());
    let team_version = team.version;
    let blocked = team.data.team.blocked;
    let apply = move |user_id: String, change: Option<MembershipRole>, adding_member: bool| {
        let team_id = team_id();
        async move {
            if *busy.peek() || blocked {
                return;
            }
            let Some(user_version) = version_of(&user_id) else {
                toaster.error("That user no longer exists. Refresh the page.");
                return;
            };
            busy.set(true);
            let versions = MembershipVersions {
                team_version,
                user_version,
            };
            let result = match change {
                Some(role) if adding_member => {
                    memberships::add(&team_id, &user_id, &MembershipChangeData { role, versions })
                        .await
                        .map(drop)
                }
                Some(role) => memberships::update(
                    &team_id,
                    &user_id,
                    &MembershipChangeData { role, versions },
                )
                .await
                .map(drop),
                None => memberships::remove(&team_id, &user_id, &versions).await,
            };
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(match (change, adding_member) {
                        (Some(_), true) => "Member added",
                        (Some(_), false) => "Role changed",
                        (None, _) => "Member removed",
                    });
                    if adding_member {
                        adding.set(false);
                    }
                    users.restart();
                    onchange.call(());
                }
                Err(ApiError::Conflict) => {
                    toaster
                        .error("The team or user changed. The page has been refreshed; try again.");
                    users.restart();
                    onchange.call(());
                }
                Err(error) => toaster.error(error.to_string()),
            }
        }
    };
    let roles = vec![
        Choice::new("member", "Member"),
        Choice::new("team_admin", "Team admin"),
    ];
    rsx! {
        div { class: "section-bar",
            span { class: "muted", {count(members.len())} }
            button { class: "button primary", r#type: "button", disabled: blocked,
                title: if blocked { "Restore this team to change members" } else { "" },
                onclick: move |_| adding.set(true),
                Icon { name: IconName::Plus } "Add member"
            }
        }
        if members.is_empty() {
            EmptyState { title: "No members yet", body: "Add the people who use this team's keys. Team admins manage its keys." }
        } else {
            div { class: "table-wrap",
                table { class: "data-table", aria_label: "Members",
                    thead { tr { th { scope: "col", "Member" } th { scope: "col", "Role" } th { class: "actions-col", span { class: "visually-hidden", "Actions" } } } }
                    tbody {
                        for member in members.iter().cloned() {
                            MemberRow {
                                key: "{member.user_id}",
                                user: everyone.iter().find(|u| u.id == member.user_id).cloned(),
                                user_id: member.user_id.clone(),
                                role: member.role.clone(),
                                roles: roles.clone(),
                                busy: busy() || blocked,
                                onrole: move |(user_id, value): (String, String)| { spawn(apply(user_id, Some(parse_role(&value)), false)); },
                                onremove: move |who: (String, String)| removing.set(Some(who)),
                            }
                        }
                    }
                }
            }
        }
        if adding() {
            super::add_member::AddMember {
                team: super::columns::display_name(&team.data.team.name, &team.id),
                candidates,
                roles: roles.clone(),
                busy: busy(),
                onadd: move |(user_id, value): (String, String)| { spawn(apply(user_id, Some(parse_role(&value)), true)); },
                onclose: move |_| adding.set(false),
            }
        }
        if let Some((user_id, label)) = removing() {
            ConfirmModal {
                title: format!("Remove {label}?"),
                body: "They lose the team's access now. Their keys stay with the team.".to_string(),
                confirm: "Remove member",
                danger: true,
                busy: busy(),
                onconfirm: move |_| {
                    removing.set(None);
                    spawn(apply(user_id.clone(), None, false));
                },
                oncancel: move |_| removing.set(None),
            }
        }
    }
}

#[component]
fn MemberRow(
    user: Option<User>,
    user_id: String,
    role: ConsoleRole,
    roles: Vec<Choice>,
    busy: bool,
    onrole: EventHandler<(String, String)>,
    onremove: EventHandler<(String, String)>,
) -> Element {
    let (label, email) = user
        .as_ref()
        .map(person)
        .unwrap_or_else(|| (user_id.clone(), None));
    let current = if role == ConsoleRole::TeamAdmin {
        "team_admin"
    } else {
        "member"
    };
    let select_id = format!("role-{user_id}");
    let for_change = user_id.clone();
    let for_remove = (user_id.clone(), label.clone());
    rsx! {
        tr {
            td {
                div { class: "cell-stack",
                    Link { class: "row-title", to: Resource::Users.detail(&user_id), "{label}" }
                    match email {
                        Some(email) => rsx! { span { class: "muted", "{email}" } },
                        None => rsx! { Id { value: user_id.clone() } },
                    }
                }
            }
            td {
                if role == ConsoleRole::GatewayAdmin {
                    span { class: "chip", "Gateway admin" }
                } else {
                    Select { id: select_id, value: current, options: roles, disabled: busy,
                        onchange: move |v: String| onrole.call((for_change.clone(), v)) }
                }
            }
            td { class: "actions-col",
                div { class: "row-actions",
                    button { class: "icon-button", r#type: "button", title: "Remove", aria_label: "Remove {label}", disabled: busy,
                        onclick: move |_| onremove.call(for_remove.clone()),
                        Icon { name: IconName::Trash }
                    }
                }
            }
        }
    }
}

fn parse_role(value: &str) -> MembershipRole {
    if value == "team_admin" {
        MembershipRole::TeamAdmin
    } else {
        MembershipRole::Member
    }
}

fn count(n: usize) -> String {
    match n {
        1 => "1 member".into(),
        n => format!("{n} members"),
    }
}
