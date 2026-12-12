use bochi_ai_wire_meta::{validate_catalog_id, validate_label};
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

/// Starts a subscription sign-in. Name a provider record, or a kind and Bochi uses (or creates)
/// that kind's provider, or an account to sign in again. Sign-in creates the account otherwise.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(schema(function = "validate_target"))]
pub struct SubscriptionConnectStartData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_catalog_id"))]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ProviderKind>,
    /// Used when sign-in does not reveal the plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SubscriptionPlan>,
    /// Account name; the email is used when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_label"))]
    pub name: Option<String>,
    /// Signs this account in again; the sign-in must come back with the account's email.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_catalog_id"))]
    pub account: Option<String>,
}
fn validate_target(body: &SubscriptionConnectStartData) -> Result<(), ValidationError> {
    match (&body.provider, body.kind, &body.account) {
        (Some(_), None, _) | (None, None, Some(_)) | (None, Some(_), None)
            if body.kind.is_none_or(ProviderKind::is_subscription) =>
        {
            Ok(())
        }
        _ => Err(ValidationError::new("target")),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionConnectData {
    pub state: String,
    pub provider: String,
    pub authorization_url: String,
    pub redirect_uri: String,
    pub expires_at: i64,
}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionConnectData {}

/// What the operator pastes back: the callback address the browser ended on. A bare code or
/// `code#state` is also read.
#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionConnectCallbackData {
    #[validate(custom(function = "validate_response"))]
    pub response: String,
}
fn validate_response(value: &str) -> Result<(), ValidationError> {
    ((1..=8192).contains(&value.trim().len()) && !value.chars().any(char::is_control))
        .then_some(())
        .ok_or_else(|| ValidationError::new("response"))
}

/// Where the plan came from: the provider's token, the operator's choice, or the kind's default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanSource {
    Detected,
    Chosen,
    Default,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionConnectedData {
    pub account: String,
    /// The provider record the account belongs to.
    #[serde(default)]
    pub provider: String,
    /// False when the sign-in matched an existing account by email and replaced its credential.
    pub created: bool,
    pub email: Option<String>,
    pub plan: SubscriptionPlan,
    pub plan_source: PlanSource,
    /// The stored plan this sign-in replaced because the provider reported another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_plan: Option<SubscriptionPlan>,
    /// What a plan change did to the account's pools.
    #[serde(default, skip_serializing_if = "PoolMovesData::is_empty")]
    pub pool_moves: PoolMovesData,
    pub expires_at: Option<i64>,
}

/// Pools a plan change moved the account between, and the models it left with no account.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoolMovesData {
    /// Pools on the old plan the account left.
    #[serde(default)]
    pub left_pools: Vec<String>,
    /// The provider's one pool on the new plan, which the account joined.
    #[serde(default)]
    pub joined_pool: Option<String>,
    /// Models routed to a pool the account left that now has no member and no fallback.
    #[serde(default)]
    pub stranded_models: Vec<String>,
    /// Models routed to a pool the account left empty that its metered fallback still serves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_models: Vec<String>,
    /// True when the provider has no pool on the new plan, so the account serves nothing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub missing_pool: bool,
}
fn is_false(value: &bool) -> bool {
    !*value
}
impl PoolMovesData {
    pub fn is_empty(&self) -> bool {
        self.left_pools.is_empty()
            && self.joined_pool.is_none()
            && self.stranded_models.is_empty()
            && self.fallback_models.is_empty()
            && !self.missing_pool
    }
}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionConnectedData {}

/// The polling answer for one sign-in. Each state has its own status tag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SubscriptionConnectStatusData {
    Pending { expires_at: i64 },
    Connected(SubscriptionConnectedData),
    Failed { message: String },
    Expired,
}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionConnectStatusData {}
