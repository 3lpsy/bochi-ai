use crate::{LongContextPriceData, ModelCapability};
use bochi_ai_wire_providers::ProviderKind;
use serde::{Deserialize, Serialize};

/// A known model whose limits and list prices fill the Add Model form. Prices are µUSD per
/// million tokens, as `ModelDeploymentConfigData` stores them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPresetData {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub upstream_model: String,
    /// The provider kinds that serve this model; a subscription kind covers its price.
    pub provider_kinds: Vec<ProviderKind>,
    pub max_input_tokens: u32,
    pub max_output_tokens: u32,
    pub timeout_seconds: u32,
    pub input_micros_per_million: i64,
    pub output_micros_per_million: i64,
    #[serde(default)]
    pub cached_input_micros_per_million: Option<i64>,
    #[serde(default)]
    pub long_context: Option<LongContextPriceData>,
    #[serde(default)]
    pub capabilities: Vec<ModelCapability>,
    /// The public page the figures come from, by name ("Anthropic pricing").
    pub source: String,
    /// That page's address, for the operator to check.
    pub source_url: String,
    /// Provider catalog entry IDs that serve this model, best first. The form suggests the first
    /// one the operator has set up: a pool for a subscription entry, else a provider.
    #[serde(default)]
    pub routes: Vec<String>,
    /// The date the figures were last checked against the source.
    pub verified_at: String,
    #[serde(default)]
    pub note: Option<String>,
}
impl bochi_ai_wire_meta::ResponsableData for ModelPresetData {}
