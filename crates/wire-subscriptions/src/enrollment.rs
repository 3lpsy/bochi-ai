use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};
fn validate_object(value: &serde_json::Value) -> Result<(), ValidationError> {
    value
        .is_object()
        .then_some(())
        .ok_or_else(|| ValidationError::new("object"))
}

#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionCredentialStoreData {
    #[validate(custom(function = "bochi_ai_wire_meta::validate_generation"))]
    pub generation: String,
    #[validate(custom(function = "validate_object"))]
    pub credential: serde_json::Value,
}
