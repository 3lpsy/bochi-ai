use bochi_ai_wire_models::ModelPresetData;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, thiserror::Error)]
#[error("the model preset catalog is malformed")]
pub struct PresetError;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    preset: Vec<ModelPresetData>,
}

static PRESETS: OnceLock<Result<Vec<ModelPresetData>, ()>> = OnceLock::new();

pub(crate) fn parse(text: &str) -> Result<Vec<ModelPresetData>, PresetError> {
    toml::from_str::<File>(text)
        .map(|f| f.preset)
        .map_err(|_| PresetError)
}

/// The checked-in presets, parsed once. A unit test proves the file parses and is in range.
pub fn presets() -> Result<&'static [ModelPresetData], PresetError> {
    PRESETS
        .get_or_init(|| parse(include_str!("../presets.toml")).map_err(|_| ()))
        .as_deref()
        .map_err(|_| PresetError)
}
