use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::{PoolMovesData, SubscriptionConnectedData};
use dioxus::prelude::*;

/// A sign-in's result: who signed in, and what a changed plan did to the account's pools.
/// The wizard shows it above its later steps; re-auth shows it when the plan changed.
/// `resumed` is the wizard re-entered for an existing account, where nobody just signed in.
/// `pools_next` is set where the next step pools the account, so no pool is offered here.
#[component]
pub(crate) fn SignedIn(
    done: SubscriptionConnectedData,
    #[props(default)] resumed: bool,
    #[props(default)] pools_next: bool,
) -> Element {
    let who = done.email.clone().unwrap_or_else(|| done.account.clone());
    if resumed {
        return rsx! {
            div { class: "note", role: "status",
                Icon { name: IconName::Info }
                span { strong { "Finishing setup for {who}" } " · {done.plan.label()}." }
            }
        };
    }
    let what = match (done.created, done.previous_plan) {
        (true, _) => "New account created.".to_owned(),
        (false, Some(old)) => format!(
            "The provider reports {}, so the plan changed from {}.",
            done.plan.label(),
            old.label()
        ),
        (false, None) => "Credential updated on the existing account.".to_owned(),
    };
    let changed = done.previous_plan.is_some();
    rsx! {
        div { class: if changed { "note warn" } else { "note good" }, role: if changed { "alert" } else { "status" },
            Icon { name: if changed { IconName::Info } else { IconName::Check } }
            div { class: "cell-stack",
                span { strong { "Signed in as {who}" } " · {done.plan.label()}. {what}" }
                PoolMoves { moves: done.pool_moves.clone(), provider: done.provider.clone(), plan: done.plan, pools_next }
            }
        }
    }
}

/// `/pools/new` prefilled for a provider and plan.
pub(crate) fn new_pool(provider: &str, plan: SubscriptionPlan) -> String {
    with_query(
        &Resource::Pools.create(),
        &[("provider", provider), ("plan", plan.name())],
    )
}

/// What a plan change did to an account's pools, one line per kind of move. `provider` and
/// `plan` are the account's now, for the pool it still needs.
#[component]
pub(crate) fn PoolMoves(
    moves: PoolMovesData,
    provider: String,
    plan: SubscriptionPlan,
    #[props(default)] pools_next: bool,
) -> Element {
    let one = |ids: &[String], single: &'static str, many: &'static str| {
        if ids.len() == 1 { single } else { many }
    };
    let serve = one(&moves.left_pools, "serves", "serve");
    let are = one(&moves.fallback_models, "is", "are");
    let them = one(&moves.stranded_models, "it", "them");
    rsx! {
        if !moves.left_pools.is_empty() {
            span { "Left " {links(&moves.left_pools, Resource::Pools)} ", which {serve} the old plan." }
        }
        if let Some(pool) = &moves.joined_pool {
            span { "Joined " Link { to: Resource::Pools.detail(pool), "{pool}" } ", the provider's pool on the new plan." }
        }
        if moves.missing_pool && pools_next {
            span { "No {plan.label()} pool yet. The next step creates one." }
        } else if moves.missing_pool {
            span {
                "No {plan.label()} pool yet, so no model can use this account. "
                Link { to: new_pool(&provider, plan), "Create a {plan.label()} pool" }
            }
        }
        if !moves.fallback_models.is_empty() {
            span { {links(&moves.fallback_models, Resource::Models)} " {are} served only by the fallback now, at metered prices." }
        }
        if !moves.stranded_models.is_empty() {
            span { "No account serves " {links(&moves.stranded_models, Resource::Models)} " now. Route {them} to a pool on the new plan." }
        }
    }
}

fn links(ids: &[String], kind: Resource) -> Element {
    rsx! {
        for (i, id) in ids.iter().enumerate() {
            span { key: "{id}",
                if i > 0 { ", " }
                Link { to: kind.detail(id), "{id}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::new_pool;
    use bochi_ai_wire_providers::SubscriptionPlan;

    #[test]
    fn the_pool_link_names_the_provider_and_plan() {
        let plan = SubscriptionPlan::from_name("max_5x").unwrap();
        assert_eq!(
            new_pool("claude", plan),
            "/pools/new?provider=claude&plan=max_5x"
        );
    }
}
