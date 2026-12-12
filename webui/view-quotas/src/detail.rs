use super::account::Account;
use super::windows::WindowBars;
use bochi_ai_webui_client_records::subscriptions;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, Id, PageHeader, Skeleton, StatusBadge, Time,
    now, use_toaster,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/quotas/:id`: one account's windows at full width, with Check now.
#[component]
pub(crate) fn QuotaDetail(id: String) -> Element {
    let toaster = use_toaster();
    let mut accounts = use_resource(super::named::load);
    let mut busy = use_signal(|| false);
    let crumbs = vec![
        Crumb::link(Resource::Quotas.plural(), Resource::Quotas.list()),
        Crumb::here(id.clone()),
    ];
    let account = match &*accounts.read() {
        None => return rsx! { PageHeader { title: id.clone(), crumbs } Skeleton {} },
        Some(Err(e)) => {
            return rsx! {
                PageHeader { title: id.clone(), crumbs }
                ErrorState { message: e.to_string(), onretry: move |_| accounts.restart() }
            };
        }
        Some(Ok(list)) => list
            .iter()
            .find(|a| a.status.id == id)
            .map(|a| Account::new(a, now())),
    };
    let Some(account) = account else {
        return rsx! {
            PageHeader { title: id.clone(), crumbs }
            EmptyState {
                title: "Account not found",
                body: "No subscription account has the ID {id}.",
                action: rsx! { Link { class: "button", to: Resource::Quotas.list(), "Back to quotas" } },
            }
        };
    };
    let check = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            async move {
                busy.set(true);
                match subscriptions::check_quota(&id).await {
                    Ok(_) => {
                        toaster.success("Quota checked");
                        accounts.restart();
                    }
                    Err(e) => toaster.error(e.to_string()),
                }
                busy.set(false);
            }
        }
    };
    let tightest = account.tightest().map_or_else(
        || "No reading yet".to_owned(),
        |left| format!("{left:.0}% left"),
    );
    let crumbs = vec![
        Crumb::link(Resource::Quotas.plural(), Resource::Quotas.list()),
        Crumb::here(account.name.clone()),
    ];
    rsx! {
        PageHeader {
            title: account.name.clone(),
            crumbs,
            aside: rsx! { StatusBadge { tone: account.state.0, label: account.state.1.clone() } },
            actions: rsx! {
                Link { class: "button", to: Resource::Subscriptions.detail(&id), "Subscription" }
                if account.can_check_quota {
                    button { class: "button primary", r#type: "button", disabled: busy(), onclick: check, Icon { name: IconName::Rotate } "Check now" }
                }
            },
        }
        dl { class: "facts-row",
            div { dt { "Account ID" } dd { Id { value: id.clone(), head: 16 } } }
            div { dt { "Checked" } dd { Time { at: account.checked_at, never: "Never" } } }
            div { dt { "Tightest window" } dd { "{tightest}" } }
        }
        if let Some(error) = &account.error {
            div { class: "form-error", role: "alert", "Last check failed: {error}" }
        }
        div { class: "panel-grid",
            section { class: "panel",
                h2 { "Windows" }
                WindowBars { windows: account.windows.clone() }
            }
        }
    }
}
