use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};
#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct PoolPreviewParams {
    #[validate(custom(function = "model_length"))]
    pub model: Option<String>,
    #[validate(custom(function = "affinity_length"))]
    pub affinity: Option<String>,
}
fn model_length(s: &str) -> Result<(), ValidationError> {
    (s.len() <= 256)
        .then_some(())
        .ok_or_else(|| ValidationError::new("length"))
}
fn affinity_length(s: &str) -> Result<(), ValidationError> {
    (s.len() <= 1024)
        .then_some(())
        .ok_or_else(|| ValidationError::new("length"))
}
#[derive(Serialize, Deserialize)]
pub struct PoolPreviewData {
    pub account: Option<String>,
    pub metered: bool,
    pub decisions: Vec<String>,
}

impl bochi_ai_wire_meta::ResponsableData for PoolPreviewData {}
