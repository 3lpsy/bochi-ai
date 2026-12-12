use super::account::{Account, accounts};
use super::card::{AccountCard, Action};
use super::command::AccountCommand;
use super::reauth::ReAuth;
use super::state::{Routing, credential, routing};
use bochi_ai_webui_kit_core::{EmptyState, ErrorState, Icon, IconName, PageHeader, Skeleton, now};
use bochi_ai_webui_kit_table::{FilterBar, FilterSelect, SearchInput, use_query_state};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/subscriptions`: every signed-in account with its credential, routing state and quota.
#[component]
pub(crate) fn AccountList() -> Element {
    let mut list = use_resource(accounts);
    let mut search = use_query_state("q", String::new());
    let mut provider = use_query_state("provider", String::new());
    let mut pending = use_signal(|| None::<(Account, Action)>);
    let at = now();
    let read = list.read();
    let loaded = match &*read {
        None => None,
        Some(Err(error)) => {
            let message = error.to_string();
            return rsx! {
                Header {}
                ErrorState { message, onretry: move |_| list.restart() }
            };
        }
        Some(Ok(all)) => Some(all.clone()),
    };
    let providers = loaded
        .iter()
        .flatten()
        .map(|a| (a.provider_id.clone(), a.provider.clone()))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_iter()
        .collect::<Vec<_>>();
    let query = search.read().trim().to_lowercase();
    let shown = loaded.as_ref().map(|all| {
        all.iter()
            .filter(|a| provider.read().is_empty() || a.provider_id == *provider.read())
            .filter(|a| {
                query.is_empty()
                    || [Some(&a.name), a.email.as_ref(), Some(&a.id)]
                        .into_iter()
                        .flatten()
                        .any(|text| text.to_lowercase().contains(&query))
            })
            .cloned()
            .collect::<Vec<_>>()
    });
    let count = loaded.as_ref().map(|all| summary(all, at.timestamp()));
    let unread = loaded.iter().flatten().any(|a| !a.status_read);
    rsx! {
        Header {}
        if unread {
            div { class: "note warn", role: "status", Icon { name: IconName::Alert }
                span { "Couldn't read account status. Credentials and quotas show as unknown until it loads." }
                button { r#type: "button", class: "button small", onclick: move |_| list.restart(), "Retry" }
            }
        }
        if loaded.as_ref().is_some_and(|all| !all.is_empty()) {
            FilterBar { count,
                SearchInput { label: "Search names or emails", value: search(), oninput: move |text| search.set(text) }
                FilterSelect { label: "Provider", all: "All providers", value: provider(), options: providers, onchange: move |v| provider.set(v) }
            }
        }
        match shown {
            None => rsx! { div { class: "account-grid", for _ in 0..3 { div { class: "account-card", Skeleton { width: "50%" } Skeleton {} Skeleton { width: "70%" } } } } },
            Some(rows) if rows.is_empty() && loaded.as_ref().is_some_and(|all| all.is_empty()) => rsx! {
                EmptyState {
                    title: "No subscriptions yet",
                    body: "Connect a Claude, ChatGPT or Google subscription and pools can route requests to it within its plan's quota.",
                    icon: IconName::Key,
                    action: rsx! { Link { class: "button primary", to: Resource::Subscriptions.create(), "Connect subscription" } },
                }
            },
            Some(rows) if rows.is_empty() => rsx! {
                EmptyState { title: "No matching subscriptions", body: "Change the search or provider filter.", icon: IconName::Search }
            },
            Some(rows) => rsx! {
                div { class: "account-grid",
                    for account in rows {
                        AccountCard {
                            key: "{account.id}",
                            account: account.clone(),
                            now: at.timestamp(),
                            onaction: move |action| pending.set(Some((account.clone(), action))),
                        }
                    }
                }
            },
        }
        match pending() {
            Some((account, Action::ReAuth)) => rsx! {
                ReAuth { account, onclose: move |_| pending.set(None), ondone: move |_| list.restart() }
            },
            Some((account, Action::Run(command))) => rsx! {
                AccountCommand { account, command, onclose: move |_| pending.set(None), ondone: move |_| list.restart() }
            },
            None => rsx! {},
        }
    }
}

#[component]
fn Header() -> Element {
    rsx! {
        PageHeader {
            title: "Subscriptions",
            subtitle: "Signed-in Claude, ChatGPT and Google accounts. Pools spread requests across them within each plan's quota.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Subscriptions.create(),
                    Icon { name: IconName::Plus }
                    "Connect subscription"
                }
            },
        }
    }
}

/// "4 accounts · 3 ready · 1 needs sign-in"
fn summary(all: &[Account], now: i64) -> String {
    let ready = all
        .iter()
        .filter(|a| routing(a, now) == Routing::Ready)
        .count();
    let signin = all
        .iter()
        .filter(|a| credential(a).is_signin_needed())
        .count();
    let mut parts = vec![match all.len() {
        1 => "1 account".to_owned(),
        n => format!("{n} accounts"),
    }];
    parts.push(format!("{ready} ready"));
    if signin > 0 {
        let verb = if signin == 1 { "needs" } else { "need" };
        parts.push(format!("{signin} {verb} sign-in"));
    }
    parts.join(" · ")
}
