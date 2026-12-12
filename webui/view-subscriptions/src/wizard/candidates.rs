use bochi_ai_wire_meta::{RecordStoreData, is_valid_id};
use bochi_ai_wire_models::{
    LongContextPriceData, ModelCapability, ModelDeploymentConfigData, ModelDeploymentData,
    ModelPresetData,
};
use bochi_ai_wire_providers::{ProviderAuth, ProviderConfigData, ProviderKind, ProviderModelData};
use std::collections::HashSet;

/// Matches the gateway rule for pool fallbacks: metered compatible provider with an API key.
pub(super) fn is_fallback_provider(provider: &ProviderConfigData) -> bool {
    provider.kind == ProviderKind::Compatible
        && provider.metered
        && provider.auth != ProviderAuth::None
}

/// List prices in µUSD per million tokens. The plan covers pool traffic; a metered fallback
/// bills at these.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Prices {
    pub input: i64,
    pub output: i64,
    pub cached: Option<i64>,
    pub long_context: Option<LongContextPriceData>,
}

impl Prices {
    fn of(p: &ModelPresetData) -> Self {
        Self {
            input: p.input_micros_per_million,
            output: p.output_micros_per_million,
            cached: p.cached_input_micros_per_million,
            long_context: p.long_context,
        }
    }
    /// The gateway refuses a $0 model wherever a metered fallback may serve it.
    pub(super) fn is_set(&self) -> bool {
        self.input > 0 || self.output > 0
    }
    fn of_model(m: &ModelDeploymentConfigData) -> Self {
        Self {
            input: m.input_micros_per_million,
            output: m.output_micros_per_million,
            cached: m.cached_input_micros_per_million,
            long_context: m.long_context,
        }
    }
}

/// One model the subscription serves, with what the wizard knows about it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Candidate {
    pub id: String,
    pub name: String,
    /// Context and output limits; none means the operator sets them in the row's drawer.
    pub limits: Option<(u32, u32)>,
    /// From a preset or the drawer; a listing alone carries none.
    pub prices: Option<Prices>,
    pub capabilities: Vec<ModelCapability>,
    pub timeout_seconds: u32,
    pub is_preset: bool,
    pub existing: Option<ModelDeploymentData>,
    /// A plan-suffixed copy already on this pool, by its ID.
    pub variant: Option<String>,
}

/// Where a candidate stands against the pool the wizard just filled.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Standing {
    New,
    /// On this pool under this ID.
    OnPool(String),
    /// Routes to another pool or provider, by its stored target.
    Elsewhere(String),
}

impl Candidate {
    pub(super) fn standing(&self, pool: &str) -> Standing {
        let here = format!("pool:{pool}");
        match (&self.existing, &self.variant) {
            (Some(m), _) if m.data.target == here => Standing::OnPool(m.id.clone()),
            (_, Some(alias)) => Standing::OnPool(alias.clone()),
            (None, None) => Standing::New,
            (Some(m), None) => Standing::Elsewhere(m.data.target.clone()),
        }
    }

    /// A new model the wizard can create now: limits known, and prices when a fallback may bill.
    pub(super) fn is_ready(&self, needs_price: bool) -> bool {
        self.existing.is_none()
            && self.limits.is_some()
            && (!needs_price || self.prices.is_some_and(|p| p.is_set()))
    }

    /// The provider an existing model calls today, which the pool can keep as its metered
    /// fallback. Offered only when the provider is fallback-eligible, the pool has no other
    /// fallback, the model is not team-owned and prices are known.
    pub(super) fn fallback(
        &self,
        pool_fallback: Option<&str>,
        eligible_fallbacks: &HashSet<String>,
    ) -> Option<String> {
        let model = self.existing.as_ref()?;
        let provider = model.data.target.strip_prefix("provider:")?;
        let priced = self.fallback_prices().is_some();
        (priced
            && model.data.resource_team.is_none()
            && eligible_fallbacks.contains(provider)
            && pool_fallback.is_none_or(|f| f == provider))
        .then(|| provider.to_owned())
    }

    /// The prices a moved model bills at on the fallback: its own, else the preset's.
    pub(super) fn fallback_prices(&self) -> Option<Prices> {
        let own = self.existing.as_ref().map(|m| Prices::of_model(&m.data));
        own.filter(Prices::is_set)
            .or(self.prices.filter(Prices::is_set))
    }

    /// The ID a second plan's copy takes, such as `claude-opus-5-5-max-20x`.
    pub(super) fn plan_alias(&self, plan: &str) -> Option<String> {
        let alias = format!("{}-{plan}", self.id);
        is_valid_id(&alias).then_some(alias)
    }

    /// The model on the pool under `alias`, at the preset's prices.
    pub(super) fn model(
        &self,
        pool: &str,
        alias: &str,
    ) -> Option<RecordStoreData<ModelDeploymentConfigData>> {
        let (max_input_tokens, max_output_tokens) = self.limits?;
        let prices = self.prices.unwrap_or_default();
        Some(RecordStoreData {
            id: alias.to_owned(),
            data: ModelDeploymentConfigData {
                target: format!("pool:{pool}"),
                upstream_model: self.id.clone(),
                input_micros_per_million: prices.input,
                output_micros_per_million: prices.output,
                cached_input_micros_per_million: prices.cached,
                long_context: prices.long_context,
                request_micros: 0,
                max_input_tokens,
                max_output_tokens,
                timeout_seconds: self.timeout_seconds,
                enabled: true,
                full_request_logging: None,
                full_request_archive_days: None,
                full_request_prune_days: None,
                resource_team: None,
                capabilities: self.capabilities.clone(),
            },
        })
    }
}

// Room for long reasoning runs on a model no preset describes.
const LISTED_TIMEOUT: u32 = 900;

/// Every model the provider lists, presets first. A preset fills prices and capabilities; the
/// smaller of its limits and the listing's wins, since a subscription route can allow less
/// than the API. `plan` is the suffix a second plan's copy takes.
pub(super) fn candidates(
    kind: ProviderKind,
    listing: &[ProviderModelData],
    presets: &[ModelPresetData],
    models: &[ModelDeploymentData],
    (pool, plan): (&str, &str),
) -> Vec<Candidate> {
    let listed = |id: &str| {
        listing
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.max_input_tokens.zip(m.max_output_tokens))
    };
    let fitting = presets.iter().filter(|p| p.provider_kinds.contains(&kind));
    let mut found: Vec<Candidate> = fitting
        .map(|p| {
            let preset = (p.max_input_tokens, p.max_output_tokens);
            let limits = listed(&p.upstream_model).map_or(preset, |(i, o)| {
                (i.min(preset.0), o.min(preset.1).min(i.min(preset.0)))
            });
            Candidate {
                id: p.upstream_model.clone(),
                name: p.name.clone(),
                limits: Some(limits),
                prices: Some(Prices::of(p)),
                capabilities: p.capabilities.clone(),
                timeout_seconds: p.timeout_seconds,
                is_preset: true,
                existing: None,
                variant: None,
            }
        })
        .collect();
    for m in listing {
        if found.iter().any(|c| c.id == m.id) {
            continue;
        }
        found.push(Candidate {
            id: m.id.clone(),
            name: m.display_name.clone().unwrap_or_else(|| m.id.clone()),
            limits: m.max_input_tokens.zip(m.max_output_tokens),
            prices: None,
            capabilities: Vec::new(),
            timeout_seconds: LISTED_TIMEOUT,
            is_preset: false,
            existing: None,
            variant: None,
        });
    }
    let here = format!("pool:{pool}");
    for c in &mut found {
        c.existing = models.iter().find(|m| m.id == c.id).cloned();
        c.variant = c.plan_alias(plan).filter(|alias| {
            models
                .iter()
                .any(|m| m.id == *alias && m.data.target == here)
        });
    }
    found
}

#[cfg(test)]
mod tests;
