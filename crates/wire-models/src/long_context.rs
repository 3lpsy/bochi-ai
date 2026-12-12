use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

/// Prices for a request whose prompt, cached tokens included, is over `threshold_tokens`. Every
/// token of such a request bills at these rates, as Anthropic and OpenAI price long prompts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(schema(function = "validate_cached"))]
pub struct LongContextPriceData {
    #[validate(range(min = 1, max = 10000000))]
    pub threshold_tokens: u32,
    #[validate(range(min = 0, max = 1000000000))]
    pub input_micros_per_million: i64,
    #[validate(range(min = 0, max = 1000000000))]
    pub output_micros_per_million: i64,
    /// Absent bills cached prompt tokens at this band's input rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, max = 1000000000))]
    pub cached_input_micros_per_million: Option<i64>,
}

fn validate_cached(band: &LongContextPriceData) -> Result<(), ValidationError> {
    band.cached_input_micros_per_million
        .is_none_or(|cached| cached <= band.input_micros_per_million)
        .then_some(())
        .ok_or_else(|| ValidationError::new("cached_price"))
}
