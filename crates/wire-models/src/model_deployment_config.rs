use crate::capability::validate_capabilities;
use crate::{LongContextPriceData, ModelCapability};
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(schema(function = "validate_prices"))]
pub struct ModelDeploymentConfigData {
    #[validate(length(min = 1, max = 137))]
    pub target: String,
    #[validate(length(min = 1, max = 256))]
    pub upstream_model: String,
    #[serde(default)]
    #[validate(range(min = 0, max = 1000000000))]
    pub input_micros_per_million: i64,
    #[serde(default)]
    #[validate(range(min = 0, max = 1000000000))]
    pub output_micros_per_million: i64,
    /// Price of prompt tokens served from the provider's cache. Absent bills them as input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, max = 1000000000))]
    pub cached_input_micros_per_million: Option<i64>,
    /// A higher price band for long prompts. Absent prices every prompt at the rates above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(nested)]
    pub long_context: Option<LongContextPriceData>,
    #[serde(default)]
    #[validate(range(min = 0, max = 1000000000))]
    pub request_micros: i64,
    #[serde(default = "default_input")]
    #[validate(range(min = 1, max = 10000000))]
    pub max_input_tokens: u32,
    #[validate(range(min = 1, max = 1000000))]
    pub max_output_tokens: u32,
    #[serde(default = "default_timeout")]
    #[validate(range(min = 1, max = 3600))]
    pub timeout_seconds: u32,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_request_logging: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, max = 3650))]
    pub full_request_archive_days: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, max = 3650))]
    pub full_request_prune_days: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_team: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[validate(length(max = 8), custom(function = "validate_capabilities"))]
    pub capabilities: Vec<ModelCapability>,
}

fn default_input() -> u32 {
    128000
}

fn default_timeout() -> u32 {
    120
}

// Reservations price every prompt token at the input rate, which is an upper bound only while
// cached tokens cost no more and a long prompt never costs less than a short one.
fn validate_prices(model: &ModelDeploymentConfigData) -> Result<(), ValidationError> {
    if model
        .cached_input_micros_per_million
        .is_some_and(|cached| cached > model.input_micros_per_million)
    {
        return Err(ValidationError::new("cached_price"));
    }
    if model.long_context.is_some_and(|band| {
        band.input_micros_per_million < model.input_micros_per_million
            || band.output_micros_per_million < model.output_micros_per_million
    }) {
        return Err(ValidationError::new("long_context_price"));
    }
    Ok(())
}

impl bochi_ai_wire_meta::RecordFields for ModelDeploymentConfigData {}
