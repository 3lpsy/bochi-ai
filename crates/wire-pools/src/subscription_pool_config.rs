use bochi_ai_wire_meta::{validate_catalog_id, validate_label};
use bochi_ai_wire_providers::SubscriptionPlan;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use validator::{Validate, ValidationError};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolStrategy {
    #[default]
    EarliestReset,
    MostRemaining,
    WeightedRoundRobin,
    Priority,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaleQuotaPolicy {
    #[default]
    Exclude,
    LastResort,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct PoolMemberData {
    #[validate(custom(function = "validate_catalog_id"))]
    pub account: String,
    #[serde(default = "one")]
    #[validate(range(min = 1, max = 100))]
    pub weight: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionPoolConfigData {
    #[serde(default)]
    #[validate(custom(function = "validate_label"))]
    pub name: Option<String>,
    #[validate(custom(function = "validate_catalog_id"))]
    pub provider: String,
    pub plan: SubscriptionPlan,
    #[validate(length(max = 128), nested, custom(function = "unique_members"))]
    pub members: Vec<PoolMemberData>,
    #[serde(default)]
    pub strategy: PoolStrategy,
    #[serde(default)]
    #[validate(range(max = 100))]
    pub reserve_percent: u8,
    #[serde(default)]
    pub stale: StaleQuotaPolicy,
    #[serde(default = "is_affinity_enabled_by_default")]
    pub affinity: bool,
    #[serde(default)]
    #[validate(custom(function = "validate_catalog_id"))]
    pub fallback: Option<String>,
    #[serde(default = "max_age")]
    #[validate(range(min = 60, max = 86400))]
    pub max_age_seconds: u32,
}

fn one() -> u16 {
    1
}
fn is_affinity_enabled_by_default() -> bool {
    true
}
fn max_age() -> u32 {
    1800
}

impl PoolStrategy {
    pub const NAMES: &[&str] = &[
        "earliest_reset",
        "most_remaining",
        "weighted_round_robin",
        "priority",
    ];
}
impl StaleQuotaPolicy {
    pub const NAMES: &[&str] = &["exclude", "last_resort"];
}
fn unique_members(members: &[PoolMemberData]) -> Result<(), ValidationError> {
    let mut seen = HashSet::new();
    members
        .iter()
        .all(|m| seen.insert(&m.account))
        .then_some(())
        .ok_or_else(|| ValidationError::new("duplicate_account"))
}

impl bochi_ai_wire_meta::RecordFields for SubscriptionPoolConfigData {}
