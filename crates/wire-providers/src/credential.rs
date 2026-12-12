use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct ProviderCredentialUpdateData {
    #[validate(custom(function = "validate_token"))]
    pub token: String,
}

pub fn is_provider_token(token: &str) -> bool {
    (1..=32 * 1024).contains(&token.len()) && token.bytes().all(|c| c.is_ascii_graphic())
}

fn validate_token(token: &str) -> Result<(), ValidationError> {
    is_provider_token(token)
        .then_some(())
        .ok_or_else(|| ValidationError::new("token"))
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ProviderCredentialUpdateResultData {
    Configured,
}
impl bochi_ai_wire_meta::ResponsableData for ProviderCredentialUpdateResultData {}

#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct ProviderCredentialStoreData {
    #[validate(custom(function = "bochi_ai_wire_meta::validate_generation"))]
    pub generation: String,
    #[validate(custom(function = "validate_token"))]
    pub token: String,
}
