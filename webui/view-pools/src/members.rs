use super::draft::{MemberDraft, PoolDraft};
use super::labels::plan_label;
use super::lookups::account_name;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Choice, EntityPicker};
use bochi_ai_wire_subscriptions::SubscriptionAccountData;
use dioxus::prelude::*;

/// The members table of the pool form: order, weight and removal, plus a picker that offers
/// only accounts on the pool's provider and plan, since the gateway refuses any other.
#[component]
pub(crate) fn MembersEditor(
    form: Signal<PoolDraft>,
    accounts: Option<Vec<SubscriptionAccountData>>,
    error: Option<String>,
    /// Why the accounts could not load, shown in the picker.
    #[props(default)]
    failed: Option<String>,
) -> Element {
    let mut form = form;
    let draft = form.read().clone();
    let known = accounts.clone().unwrap_or_default();
    let find = |id: &str| known.iter().find(|a| a.id == id);
    let weighted = draft.strategy == "weighted_round_robin";
    let ready = !draft.provider.is_empty() && !draft.plan.is_empty();
    let options = accounts.map(|all| {
        all.into_iter()
            .filter(|a| a.data.provider == draft.provider && a.data.plan.name() == draft.plan)
            .filter(|a| !draft.members.iter().any(|m| m.account == a.id))
            .map(|a| {
                let hint = a.data.email.clone().unwrap_or_else(|| a.id.clone());
                Choice::new(a.id.clone(), account_name(&a)).hint(hint)
            })
            .collect::<Vec<_>>()
    });
    let last = draft.members.len().saturating_sub(1);
    // Only the weight that fails turns red, through its own aria-invalid, never the whole field.
    rsx! {
        div { class: "field",
            span { class: "field-label", "Accounts" }
            if draft.members.is_empty() {
                p { class: "members-empty", "No accounts yet. An empty pool sends every request to its fallback." }
            } else {
                div { class: "table-wrap",
                    table { class: "data-table members-table",
                        thead { tr {
                            th { "#" } th { "Account" } th { "Plan" }
                            th { class: "end", "Weight" }
                            th { class: "actions-col", span { class: "visually-hidden", "Actions" } }
                        } }
                        tbody {
                            for (index, member) in draft.members.iter().enumerate() {
                                {
                                    let account = find(&member.account);
                                    let name = account.map_or_else(|| member.account.clone(), account_name);
                                    let email = account.and_then(|a| a.data.email.clone());
                                    let plan = account.map_or("—", |a| plan_label(a.data.plan.name()));
                                    rsx! {
                                        tr { key: "{member.account}",
                                            td { class: "muted", "{index + 1}" }
                                            td { div { class: "cell-stack",
                                                strong { "{name}" }
                                                span { class: "muted", "{email.as_deref().unwrap_or(member.account.as_str())}" }
                                            } }
                                            td { "{plan}" }
                                            td { class: "end",
                                                input { class: "control weight", r#type: "text", inputmode: "numeric", maxlength: 3, autocomplete: "off",
                                                    aria_label: "Weight of {name}", disabled: !weighted, value: "{member.weight}",
                                                    aria_invalid: "{weighted && !matches!(member.weight.trim().parse::<u16>(), Ok(1..=100))}",
                                                    oninput: move |e| if let Some(m) = form.write().members.get_mut(index) { m.weight = e.value(); },
                                                }
                                            }
                                            td { class: "actions-col", div { class: "row-actions",
                                                button { class: "icon-button", r#type: "button", title: "Move up", aria_label: "Move {name} up", disabled: index == 0,
                                                    onclick: move |_| form.write().shift(index, -1), Icon { name: IconName::SortUp } }
                                                button { class: "icon-button", r#type: "button", title: "Move down", aria_label: "Move {name} down", disabled: index == last,
                                                    onclick: move |_| form.write().shift(index, 1), Icon { name: IconName::SortDown } }
                                                button { class: "icon-button", r#type: "button", title: "Remove", aria_label: "Remove {name}",
                                                    onclick: move |_| {
                                                        let mut f = form.write();
                                                        if index < f.members.len() {
                                                            f.members.remove(index);
                                                        }
                                                    }, Icon { name: IconName::Trash } }
                                            } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            EntityPicker {
                id: "pool-add-member",
                value: "",
                disabled: !ready,
                placeholder: if ready { "Add an account" } else { "Choose the provider and plan first" },
                options,
                error: failed,
                onchange: move |account: String| {
                    if !account.is_empty() {
                        form.write().members.push(MemberDraft { account, weight: "1".into() });
                    }
                },
            }
            p { class: "field-help",
                if weighted { "Order breaks ties. Weight sets each account's share of requests." } else { "Order sets priority and breaks ties. Weights apply to weighted rotation only." }
            }
            if let Some(error) = error {
                p { class: "field-error", role: "alert", "{error}" }
            }
        }
    }
}
