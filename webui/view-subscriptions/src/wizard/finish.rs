use crate::signed_in::SignedIn;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_subscriptions::SubscriptionConnectedData;
use dioxus::prelude::*;

/// The end of the wizard: what now exists and where to go next.
#[component]
pub(super) fn Finished(
    done: Option<SubscriptionConnectedData>,
    pool: Option<String>,
    models: Vec<String>,
    #[props(default)] resumed: bool,
    /// Returns to "Add to pool" for an account that skipped it.
    onpool: EventHandler<()>,
) -> Element {
    let playground = models
        .first()
        .map(|m| with_query("/playground", &[("model", m.as_str())]));
    rsx! {
        if let Some(done) = &done {
            SignedIn { done: done.clone(), resumed }
        }
        section { class: "wizard-step finish",
            h2 { Icon { name: IconName::Check } " Ready" }
            dl { class: "settings-list",
                if let Some(done) = &done {
                    div { dt { "Account" }
                        dd {
                            Link { to: Resource::Subscriptions.detail(&done.account), {done.email.clone().unwrap_or_else(|| done.account.clone())} }
                            " · {done.plan.label()}"
                        }
                    }
                }
                div { dt { "Pool" }
                    dd {
                        match &pool {
                            Some(id) => rsx! { Link { to: Resource::Pools.detail(id), code { "{id}" } } },
                            None => rsx! {
                                span { class: "muted", "None. Models cannot use this account until it joins a pool. " }
                                if done.is_some() {
                                    button { r#type: "button", class: "button link", onclick: move |_| onpool.call(()), "Add to a pool" }
                                }
                            },
                        }
                    }
                }
                div { dt { "Models" }
                    dd {
                        if models.is_empty() {
                            span { class: "muted", "None added" }
                        } else {
                            span { class: "chips",
                                for m in models.iter() {
                                    Link { key: "{m}", class: "chip", to: Resource::Models.detail(m), "{m}" }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "wizard-actions",
                if let Some(done) = &done {
                    Link { class: "button", to: Resource::Subscriptions.detail(&done.account), "View account" }
                } else if let Some(id) = &pool {
                    Link { class: "button", to: Resource::Pools.detail(id), "View pool" }
                }
                if !models.is_empty() {
                    Link { class: "button", to: Resource::Models.list(), "View models" }
                }
                if let Some(to) = playground {
                    Link { class: "button primary", to, Icon { name: IconName::Play } "Try in playground" }
                }
            }
        }
    }
}
