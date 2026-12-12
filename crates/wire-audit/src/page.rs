use crate::AuditEventData;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuditEventListParams {
    pub before: Option<i64>,
    pub limit: Option<u32>,
    /// Exact administrator name, as shown in the `actor` column.
    pub actor: Option<String>,
    /// One of `AUDITED_RESOURCES`.
    pub resource: Option<String>,
    /// Only record changes (created, updated, deleted), not the request start and finish rows.
    #[serde(default)]
    pub changes_only: bool,
}

/// The record kinds whose changes the audit log keeps.
pub const AUDITED_RESOURCES: &[&str] = &[
    "teams",
    "users",
    "keys",
    "budgets",
    "models",
    "providers",
    "subscriptions",
    "pools",
    "policies",
    "settings",
    "request_captures",
    "oidc",
];

impl AuditEventListParams {
    pub fn is_valid(&self) -> bool {
        self.limit.is_none_or(|limit| (1..=100).contains(&limit))
            && self.before.is_none_or(|cursor| cursor >= 1)
            && self.actor.as_deref().is_none_or(|actor| {
                (1..=128).contains(&actor.len()) && !actor.chars().any(char::is_control)
            })
            && self
                .resource
                .as_deref()
                .is_none_or(|kind| AUDITED_RESOURCES.contains(&kind))
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AuditEventListData {
    pub items: Vec<AuditEventData>,
    pub next_cursor: Option<i64>,
    /// Every event that matches the filters, across all pages.
    #[serde(default)]
    pub total: u64,
}
impl bochi_ai_wire_meta::ResponsableData for AuditEventListData {}
