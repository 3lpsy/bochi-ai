use bochi_ai_wire_meta::{validate_catalog_id, validate_label};
use bochi_ai_wire_providers::SubscriptionPlan;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionAccountConfigData {
    #[validate(custom(function = "validate_label"))]
    pub name: Option<String>,
    #[validate(custom(function = "validate_catalog_id"))]
    pub provider: String,
    pub plan: SubscriptionPlan,
    #[serde(default = "is_enabled_by_default")]
    pub enabled: bool,
    /// The signed-in identity, captured at sign-in. It labels the account and finds it again on re-auth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_email"))]
    pub email: Option<String>,
}
fn is_enabled_by_default() -> bool {
    true
}

pub fn is_email(value: &str) -> bool {
    (3..=254).contains(&value.len())
        && value.split_once('@').is_some_and(|(user, host)| {
            !user.is_empty() && host.contains('.') && !host.contains('@')
        })
        && value.bytes().all(|c| c.is_ascii_graphic())
}
fn validate_email(value: &str) -> Result<(), ValidationError> {
    is_email(value)
        .then_some(())
        .ok_or_else(|| ValidationError::new("email"))
}

impl bochi_ai_wire_meta::RecordFields for SubscriptionAccountConfigData {}
