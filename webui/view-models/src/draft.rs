use super::target::{Target, TargetKind};
pub(crate) use band::BandDraft;
use bochi_ai_webui_kit_form::count_text;
use bochi_ai_wire_models::{ModelCapability, ModelDeploymentConfigData, ModelPresetData};

/// What the operator typed on the model form, as text, before it becomes a record.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ModelDraft {
    pub alias: String,
    pub target_kind: TargetKind,
    pub target_id: String,
    pub upstream: String,
    pub max_input: String,
    pub max_output: String,
    pub timeout: String,
    pub input: String,
    pub output: String,
    pub cached: String,
    pub request: String,
    pub capabilities: Vec<ModelCapability>,
    /// The long-prompt band, from a preset, the stored model or "Add long-prompt pricing".
    pub long_context: Option<BandDraft>,
    pub resource_team: String,
    pub enabled: bool,
    #[serde(default)]
    pub full_request_logging: Option<bool>,
    #[serde(default)]
    pub full_request_archive_days: String,
    #[serde(default)]
    pub full_request_prune_days: String,
}

/// What a "new model" link may carry: `target`, `upstream`, `max_input` and `max_output`.
#[derive(Default)]
pub(crate) struct ModelLink<'a> {
    pub target: Option<&'a str>,
    pub upstream: Option<&'a str>,
    pub max_input: Option<&'a str>,
    pub max_output: Option<&'a str>,
}

/// Dollars for an input box, with cents always shown: "4.00", "0.20", "0.125".
fn usd_from_micros(micros: i64) -> String {
    let text = bochi_ai_webui_format::usd_from_micros(micros);
    match text.split_once('.') {
        None => format!("{text}.00"),
        Some((_, cents)) if cents.len() == 1 => format!("{text}0"),
        Some(_) => text,
    }
}

impl ModelDraft {
    pub(crate) fn blank() -> Self {
        Self {
            alias: String::new(),
            target_kind: TargetKind::Provider,
            target_id: String::new(),
            upstream: String::new(),
            max_input: "128000".into(),
            max_output: String::new(),
            timeout: "120".into(),
            input: String::new(),
            output: String::new(),
            cached: String::new(),
            request: String::new(),
            capabilities: Vec::new(),
            long_context: None,
            resource_team: String::new(),
            enabled: true,
            full_request_logging: None,
            full_request_archive_days: String::new(),
            full_request_prune_days: String::new(),
        }
    }

    /// Fills limits, prices and capabilities from a preset; the route stays the operator's choice.
    pub(crate) fn apply_preset(&mut self, preset: &ModelPresetData) {
        self.alias = preset.id.clone();
        self.upstream = preset.upstream_model.clone();
        self.max_input = count_text(preset.max_input_tokens);
        self.max_output = count_text(preset.max_output_tokens);
        self.timeout = count_text(preset.timeout_seconds);
        self.input = usd_from_micros(preset.input_micros_per_million);
        self.output = usd_from_micros(preset.output_micros_per_million);
        self.cached = preset
            .cached_input_micros_per_million
            .map(usd_from_micros)
            .unwrap_or_default();
        self.capabilities = preset.capabilities.clone();
        self.long_context = preset.long_context.as_ref().map(BandDraft::from_band);
    }

    /// Takes the target, upstream model and limits a link carried, as a provider's "Create model"
    /// link does. Values that do not parse are ignored; the form validates the rest on save.
    pub(crate) fn apply_link(&mut self, link: &ModelLink<'_>) {
        if let Some(target) = link.target.and_then(Target::parse) {
            self.target_kind = target.kind();
            self.target_id = target.id().to_owned();
        }
        if let Some(model) = link.upstream.filter(|m| m.len() <= 256) {
            self.upstream = model.to_owned();
            if self.alias.is_empty() && bochi_ai_webui_paths::id_problem(model).is_none() {
                self.alias = model.to_owned();
            }
        }
        let count = |v: Option<&str>| v.and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 0);
        if let Some(n) = count(link.max_input) {
            self.max_input = count_text(n);
        }
        if let Some(n) = count(link.max_output) {
            self.max_output = count_text(n);
        }
    }

    pub(crate) fn from_model(id: &str, model: &ModelDeploymentConfigData) -> Self {
        let target = Target::parse(&model.target);
        Self {
            alias: id.to_owned(),
            target_kind: target.as_ref().map_or(TargetKind::Provider, Target::kind),
            target_id: target
                .as_ref()
                .map(|t| t.id().to_owned())
                .unwrap_or_default(),
            upstream: model.upstream_model.clone(),
            max_input: count_text(model.max_input_tokens),
            max_output: count_text(model.max_output_tokens),
            timeout: count_text(model.timeout_seconds),
            input: usd_from_micros(model.input_micros_per_million),
            output: usd_from_micros(model.output_micros_per_million),
            cached: model
                .cached_input_micros_per_million
                .map(usd_from_micros)
                .unwrap_or_default(),
            request: usd_from_micros(model.request_micros),
            capabilities: model.capabilities.clone(),
            long_context: model.long_context.as_ref().map(BandDraft::from_band),
            resource_team: model.resource_team.clone().unwrap_or_default(),
            enabled: model.enabled,
            full_request_logging: model.full_request_logging,
            full_request_archive_days: model
                .full_request_archive_days
                .map(count_text)
                .unwrap_or_default(),
            full_request_prune_days: model
                .full_request_prune_days
                .map(count_text)
                .unwrap_or_default(),
        }
    }

    pub(crate) fn target(&self) -> Option<Target> {
        Target::new(self.target_kind, &self.target_id)
    }

    pub(crate) fn toggle(&mut self, capability: ModelCapability) {
        if let Some(at) = self.capabilities.iter().position(|c| *c == capability) {
            self.capabilities.remove(at);
        } else {
            self.capabilities.push(capability);
        }
    }
}

mod band;
mod check;
#[cfg(test)]
mod tests;
