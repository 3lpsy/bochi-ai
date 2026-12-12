use super::lookups::BudgetFacts;
use bochi_ai_webui_format::{EMPTY, money};
use bochi_ai_webui_kit_core::{Chips, Icon, IconName, SpendMeter};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// What the overview tab shows about one key.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeyFacts {
    pub id: String,
    pub spend: i64,
    pub limit: Option<i64>,
    pub budget: Option<BudgetFacts>,
    pub models: Vec<String>,
    pub fingerprint: Option<String>,
    pub secret_hint: Option<String>,
    /// Revoked and expired keys cannot rotate.
    pub can_rotate: bool,
}

impl KeyFacts {
    /// The cap that stops the key first: the lower of its monthly limit and its budget's cap.
    pub(crate) fn effective_cap(&self) -> Option<i64> {
        let budget = self.budget.as_ref().and_then(|b| b.cap);
        match (self.limit, budget) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

/// Spend, limits, credential and models, then 30 days of spend and the latest requests.
#[component]
pub(crate) fn Overview(facts: KeyFacts, onrotate: EventHandler<()>) -> Element {
    let cap = facts.effective_cap();
    rsx! {
        div { class: "panel-grid",
            section { class: "panel stat",
                h2 { "Spend this month" }
                SpendMeter { used: facts.spend, limit: cap }
                p { class: "muted", "Against the lower of the monthly limit and the budget. Resets on the 1st (UTC)." }
            }
            section { class: "panel",
                h2 { "Limits" }
                dl { class: "mini-facts",
                    div { dt { "Monthly limit" } dd { {facts.limit.map_or_else(|| "None".into(), money)} } }
                    div { dt { "Budget" } dd {
                        match facts.budget.clone() {
                            Some(b) => rsx! {
                                Link { class: "truncate", title: "{b.name}", to: Resource::Budgets.detail(&b.id), "{b.name}" }
                                span { class: "muted", " · {b.cap.map_or_else(|| \"no cap\".into(), money)}" }
                            },
                            None => rsx! { "None" },
                        }
                    } }
                    div { dt { "Stops at" } dd { strong { {cap.map_or_else(|| "No cap".into(), money)} } } }
                }
            }
            section { class: "panel",
                h2 { "Secret" }
                dl { class: "mini-facts",
                    div { dt { "Hint" } dd { span { class: "hint-mono", {facts.secret_hint.clone().unwrap_or_else(|| EMPTY.into())} } } }
                    div { dt { "Fingerprint" } dd {
                        match facts.fingerprint.clone() {
                            Some(value) => rsx! { span { class: "hint-mono truncate", title: "{value}", {fingerprint(&value)} } },
                            None => rsx! { span { class: "muted", "{EMPTY}" } },
                        }
                    } }
                }
                if facts.can_rotate {
                    button { class: "button", r#type: "button", onclick: move |_| onrotate.call(()),
                        Icon { name: IconName::Rotate } "Rotate secret"
                    }
                }
            }
            section { class: "panel",
                h2 { "Models" }
                Chips { items: facts.models.clone(), max: 12, mono: true }
            }
        }
        super::spend_chart::KeySpendChart { key_id: facts.id.clone() }
        super::recent::RecentRequests { key_id: facts.id.clone() }
    }
}

/// "SHA-256 · …9d8e7f": the gateway's SHA-256 hex digest, cut to enough to compare by eye.
fn fingerprint(value: &str) -> String {
    let digest = value.strip_prefix("sha256:").unwrap_or(value);
    let tail = digest
        .get(digest.len().saturating_sub(6)..)
        .unwrap_or(digest);
    format!("SHA-256 · …{tail}")
}

#[cfg(test)]
mod tests {
    use super::KeyFacts;
    use crate::lookups::BudgetFacts;

    #[test]
    fn the_lower_cap_stops_the_key() {
        let mut facts = KeyFacts {
            id: "vk-1".into(),
            spend: 0,
            limit: Some(60_000_000),
            budget: None,
            models: Vec::new(),
            fingerprint: None,
            secret_hint: None,
            can_rotate: true,
        };
        assert_eq!(facts.effective_cap(), Some(60_000_000));
        facts.budget = Some(BudgetFacts {
            id: "b".into(),
            name: "B".into(),
            cap: Some(25_000_000),
        });
        assert_eq!(facts.effective_cap(), Some(25_000_000));
        facts.limit = None;
        assert_eq!(facts.effective_cap(), Some(25_000_000));
        facts.budget = None;
        assert_eq!(facts.effective_cap(), None);
    }
}
