use super::lookups::account_name;
use bochi_ai_webui_account_state::Credential;
use bochi_ai_webui_client_records::subscriptions;
use bochi_ai_webui_kit_core::{EmptyState, StatusBadge, now};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_pools::PoolMemberData;
use bochi_ai_wire_subscriptions::SubscriptionStatusData;
use dioxus::prelude::*;

/// The pool's members in priority order with each account's credential and lowest quota.
#[component]
pub(crate) fn Roster(members: Vec<PoolMemberData>, weighted: bool) -> Element {
    let accounts = use_resource(super::lookups::accounts);
    let status = use_resource(subscriptions::status);
    if members.is_empty() {
        return rsx! { EmptyState { title: "No accounts in this pool", body: "Every request goes to the fallback until you add accounts.",
        action: rsx! { Link { class: "button", to: Resource::Subscriptions.list(), "Open subscriptions" } } } };
    }
    let known = accounts
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let health = status
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {
        div { class: "table-wrap",
            table { class: "data-table members-table",
                thead { tr {
                    th { "#" } th { "Account" } th { "Credential" } th { "Quota left" }
                    if weighted { th { class: "end", "Weight" } }
                } }
                tbody {
                    for (index, member) in members.iter().enumerate() {
                        {
                            let account = known.iter().find(|a| a.id == member.account);
                            let name = account.map_or_else(|| member.account.clone(), account_name);
                            let email = account.and_then(|a| a.data.email.clone()).unwrap_or_else(|| member.account.clone());
                            let row = health.iter().find(|s| s.id == member.account);
                            rsx! {
                                tr { key: "{member.account}",
                                    td { class: "muted", "{index + 1}" }
                                    td { div { class: "cell-stack",
                                        Link { class: "row-title", to: Resource::Subscriptions.detail(&member.account), "{name}" }
                                        span { class: "muted", "{email}" }
                                    } }
                                    td { {credential(row)} }
                                    td { {quota(row)} }
                                    if weighted { td { class: "end", "{member.weight}" } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn credential(row: Option<&SubscriptionStatusData>) -> Element {
    let Some(row) = row else {
        return rsx! { span { class: "muted", "—" } };
    };
    let state = Credential::of(Some(row), true);
    rsx! { StatusBadge { tone: state.tone(), label: state.label(now()) } }
}

/// The tightest window decides whether the account can take a request, so show that one.
fn quota(row: Option<&SubscriptionStatusData>) -> Element {
    let lowest = row.and_then(|r| {
        r.windows
            .iter()
            .map(|w| w.remaining_percent)
            .reduce(f64::min)
    });
    match lowest {
        None => rsx! { span { class: "muted", "Unknown" } },
        Some(left) => {
            let class = if left < 10.0 {
                "meter bad"
            } else if left < 30.0 {
                "meter warn"
            } else {
                "meter"
            };
            rsx! {
                div { class: "quota-cell",
                    div { class, i { style: "width:{left.clamp(0.0, 100.0)}%" } }
                    span { "{left.round()}%" }
                }
            }
        }
    }
}
