use bochi_ai_wire_pools::{PoolStrategy, StaleQuotaPolicy};
use bochi_ai_wire_providers::SubscriptionPlan;

pub(crate) const STRATEGIES: [PoolStrategy; 4] = [
    PoolStrategy::EarliestReset,
    PoolStrategy::MostRemaining,
    PoolStrategy::WeightedRoundRobin,
    PoolStrategy::Priority,
];
pub(crate) const STALE: [StaleQuotaPolicy; 2] =
    [StaleQuotaPolicy::Exclude, StaleQuotaPolicy::LastResort];

pub(crate) const fn strategy_name(s: PoolStrategy) -> &'static str {
    match s {
        PoolStrategy::EarliestReset => "earliest_reset",
        PoolStrategy::MostRemaining => "most_remaining",
        PoolStrategy::WeightedRoundRobin => "weighted_round_robin",
        PoolStrategy::Priority => "priority",
    }
}
pub(crate) const fn strategy_label(s: PoolStrategy) -> &'static str {
    match s {
        PoolStrategy::EarliestReset => "Earliest reset",
        PoolStrategy::MostRemaining => "Most remaining",
        PoolStrategy::WeightedRoundRobin => "Weighted rotation",
        PoolStrategy::Priority => "Priority order",
    }
}
pub(crate) const fn strategy_help(s: PoolStrategy) -> &'static str {
    match s {
        PoolStrategy::EarliestReset => {
            "Spend the account whose quota resets soonest, so allowance is not wasted."
        }
        PoolStrategy::MostRemaining => "Send each request to the account with the most quota left.",
        PoolStrategy::WeightedRoundRobin => {
            "Rotate through accounts in proportion to their weights."
        }
        PoolStrategy::Priority => {
            "Use the first eligible account in member order; later ones are standby."
        }
    }
}
pub(crate) fn strategy_from_name(name: &str) -> Option<PoolStrategy> {
    STRATEGIES.into_iter().find(|s| strategy_name(*s) == name)
}

pub(crate) const fn stale_name(s: StaleQuotaPolicy) -> &'static str {
    match s {
        StaleQuotaPolicy::Exclude => "exclude",
        StaleQuotaPolicy::LastResort => "last_resort",
    }
}
pub(crate) const fn stale_label(s: StaleQuotaPolicy) -> &'static str {
    match s {
        StaleQuotaPolicy::Exclude => "Skip the account",
        StaleQuotaPolicy::LastResort => "Use it as a last resort",
    }
}
pub(crate) fn stale_from_name(name: &str) -> Option<StaleQuotaPolicy> {
    STALE.into_iter().find(|s| stale_name(*s) == name)
}

pub(crate) fn plan_label(name: &str) -> &'static str {
    SubscriptionPlan::from_name(name).map_or("—", SubscriptionPlan::label)
}

/// Pool IDs share the URL with `/pools/new` and the static server, so those are refused too.
pub(crate) fn id_problem(id: &str) -> Option<&'static str> {
    if id.is_empty() {
        Some("Give the pool an ID, for example claude-max.")
    } else if !bochi_ai_wire_meta::is_catalog_id(id) || id.contains('.') {
        Some("Use up to 128 letters, digits, dashes or underscores.")
    } else if id == "new" {
        Some("\"new\" is reserved. Pick another ID.")
    } else {
        None
    }
}
