use super::account::Account;
use super::command::Command;
use super::state::{Credential, credential, routing};
use bochi_ai_webui_kit_core::{IconName, Id, StatusBadge};
use bochi_ai_webui_kit_table::{MenuItem, RowActions};
use bochi_ai_webui_paths::Resource;
use bochi_ai_webui_view_quotas::{WindowBars, windows};
use dioxus::prelude::*;

/// What a card asks its page to do: run a command or sign the account in again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Run(Command),
    ReAuth,
}

/// One account: who it is, whether it works, whether it routes and how much quota is left.
#[component]
pub(crate) fn AccountCard(account: Account, now: i64, onaction: EventHandler<Action>) -> Element {
    let at = chrono::DateTime::from_timestamp(now, 0).unwrap_or_default();
    let credential = credential(&account);
    let routing = routing(&account, now);
    let quota = account
        .status
        .as_ref()
        .map(|s| s.windows.clone())
        .unwrap_or_default();
    let item = |label: &str, icon: IconName, danger: bool, action: Action| MenuItem {
        label: label.into(),
        icon,
        danger,
        onselect: Callback::new(move |_| onaction.call(action)),
    };
    let toggle = if account.enabled {
        item("Pause", IconName::Pause, false, Action::Run(Command::Pause))
    } else {
        item(
            "Resume",
            IconName::Play,
            false,
            Action::Run(Command::Resume),
        )
    };
    let mut menu = vec![
        item("Sign in again", IconName::Rotate, false, Action::ReAuth),
        toggle,
    ];
    if account.is_quota_checkable() {
        menu.push(item(
            "Check quota",
            IconName::Check,
            false,
            Action::Run(Command::CheckQuota),
        ));
    }
    menu.push(item(
        "Delete",
        IconName::Trash,
        true,
        Action::Run(Command::Delete),
    ));
    let detail = Resource::Subscriptions.detail(&account.id);
    let mut sub = format!("{} · {}", account.provider, account.plan_label());
    if let Some(email) = account.email.as_ref().filter(|e| **e != account.name) {
        sub.push_str(&format!(" · {email}"));
    }
    rsx! {
        article { class: "account-card", onclick: move |_| { navigator().push(detail.clone()); },
            header { class: "account-head",
                div { class: "cell-stack",
                    Link { class: "row-title", to: Resource::Subscriptions.detail(&account.id), "{account.name}" }
                    span { class: "account-sub", title: "{sub}", "{sub}" }
                }
                RowActions {
                    name: account.name.clone(),
                    edit: Resource::Subscriptions.edit(&account.id),
                    menu,
                }
            }
            div { class: "account-badges",
                // A working credential goes without saying; the routing badge carries the state.
                if credential != Credential::Connected {
                    StatusBadge { tone: credential.tone(), label: credential.label(at) }
                }
                StatusBadge { tone: routing.tone(), label: routing.label() }
            }
            WindowBars { windows: windows(&quota), compact: true }
            footer { class: "account-foot",
                span { onclick: move |event| event.stop_propagation(), Id { value: account.id.clone() } }
                if credential.is_signin_needed() {
                    button { r#type: "button", class: "button small primary",
                        onclick: move |event| { event.stop_propagation(); onaction.call(Action::ReAuth); },
                        "Sign in again"
                    }
                } else if account.is_setup_unfinished() {
                    // In no pool: the wizard resumes at "Add to pool" for this account.
                    span { onclick: move |event| event.stop_propagation(),
                        Link { class: "button small primary", to: crate::wizard::finish_setup(&account.id), "Finish setup" }
                    }
                }
            }
        }
    }
}
