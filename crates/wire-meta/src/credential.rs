use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialStateData {
    pub configured: bool,
    pub generation: String,
}

impl crate::ResponsableData for CredentialStateData {}

#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct CredentialGenerationParams {
    #[validate(custom(function = "validate_generation"))]
    pub generation: String,
}

pub fn validate_generation(value: &str) -> Result<(), ValidationError> {
    (value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then_some(())
    .ok_or_else(|| ValidationError::new("generation"))
}
