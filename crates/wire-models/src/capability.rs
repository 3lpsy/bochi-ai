use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use validator::ValidationError;

/// What a model accepts or does beyond plain text chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    Vision,
    Tools,
    Reasoning,
    Embeddings,
}
impl ModelCapability {
    pub const NAMES: &[&str] = &["vision", "tools", "reasoning", "embeddings"];
}

pub(crate) fn validate_capabilities(values: &[ModelCapability]) -> Result<(), ValidationError> {
    let mut seen = HashSet::new();
    values
        .iter()
        .all(|c| seen.insert(*c))
        .then_some(())
        .ok_or_else(|| ValidationError::new("duplicate_capability"))
}
