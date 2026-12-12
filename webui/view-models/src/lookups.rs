use bochi_ai_webui_account_state::Routing;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{lookups, pools, providers, subscriptions};
use bochi_ai_webui_kit_core::{Tone, now};
use bochi_ai_webui_kit_form::Choice;
use bochi_ai_wire_providers::ProviderKind;

/// A provider or pool a model can route to, with what the form needs to know about it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Destination {
    pub choice: Choice,
    /// The provider whose model listing applies: the provider itself, or the pool's provider.
    pub provider: String,
    pub kind: Option<ProviderKind>,
    pub base_url: Option<String>,
    /// A pool's members the router would pick now; `None` when unknown or not a pool.
    pub ready: Option<usize>,
    pub members: usize,
    /// A pool's metered fallback provider.
    pub fallback: Option<String>,
    /// A provider's on switch; pools are always on.
    pub enabled: bool,
}

/// A model's status: paused, serving, a missing or paused target, or a pool with no account ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Health {
    Off,
    Serving,
    /// True when the pool's metered fallback still serves.
    NoReadyAccount(bool),
    ProviderOff,
    Missing(crate::target::TargetKind),
    /// Plan accounts serve it, but the pool's metered fallback refuses a model with no prices.
    NeedsPrices,
}

impl Health {
    pub(crate) fn badge(self) -> (Tone, &'static str) {
        match self {
            Self::Off => (Tone::Neutral, "Paused"),
            Self::Serving => (Tone::Good, "Serving"),
            // The fallback still answers, so it warns rather than fails.
            Self::NoReadyAccount(true) => (Tone::Warn, "No ready account"),
            Self::NoReadyAccount(false) => (Tone::Bad, "No ready account"),
            Self::ProviderOff => (Tone::Warn, "Provider off"),
            Self::NeedsPrices => (Tone::Warn, "Needs prices"),
            Self::Missing(crate::target::TargetKind::Pool) => (Tone::Bad, "Pool missing"),
            Self::Missing(crate::target::TargetKind::Provider) => (Tone::Bad, "Provider missing"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Destinations {
    pub providers: Vec<Destination>,
    pub pools: Vec<Destination>,
    /// False until the lists are read, so health reads Serving rather than Missing meanwhile.
    pub loaded: bool,
}

impl Destinations {
    /// The display name of a stored target, or its ID when the record is gone.
    pub(crate) fn name(&self, target: &crate::target::Target) -> String {
        let list = match target.kind() {
            crate::target::TargetKind::Provider => &self.providers,
            crate::target::TargetKind::Pool => &self.pools,
        };
        list.iter()
            .find(|d| d.choice.value == target.id())
            .map_or_else(|| target.id().to_owned(), |d| d.choice.label.clone())
    }
    /// Providers a model may target directly. A subscription provider serves only through a pool.
    pub(crate) fn direct_providers(&self) -> impl Iterator<Item = &Destination> {
        self.providers
            .iter()
            .filter(|d| d.kind == Some(ProviderKind::Compatible))
    }
    /// Whether a model on this target can be served now, as its status badge says it.
    pub(crate) fn health(
        &self,
        target: Option<&crate::target::Target>,
        enabled: bool,
        priced: bool,
    ) -> Health {
        let Some(target) = target.filter(|_| enabled && self.loaded) else {
            return if enabled {
                Health::Serving
            } else {
                Health::Off
            };
        };
        match self.find(target) {
            None => Health::Missing(target.kind()),
            Some(d) if !d.enabled => Health::ProviderOff,
            Some(d) if d.ready == Some(0) => Health::NoReadyAccount(d.fallback.is_some() && priced),
            Some(d) if d.fallback.is_some() && !priced => Health::NeedsPrices,
            Some(_) => Health::Serving,
        }
    }
    pub(crate) fn find(&self, target: &crate::target::Target) -> Option<&Destination> {
        let list = match target.kind() {
            crate::target::TargetKind::Provider => &self.providers,
            crate::target::TargetKind::Pool => &self.pools,
        };
        list.iter().find(|d| d.choice.value == target.id())
    }
}

/// Whether a model carries any price, which a metered fallback needs before it serves.
pub(crate) fn is_priced(model: &bochi_ai_wire_models::ModelDeploymentConfigData) -> bool {
    model.request_micros != 0
        || model.input_micros_per_million != 0
        || model.output_micros_per_million != 0
}

pub(crate) async fn destinations() -> Result<Destinations, ApiError> {
    let providers = providers::choices().await?;
    // Health is a bonus: a failed status read leaves readiness unknown, not the page broken.
    let health = subscriptions::status().await.ok();
    let accounts = subscriptions::choices().await.unwrap_or_default();
    let at = now().timestamp();
    // The router skips a member on another provider or plan, so health does too.
    let ready = |pool: &bochi_ai_wire_pools::SubscriptionPoolConfigData| {
        let health = health.as_ref()?;
        Some(
            pool.members
                .iter()
                .filter(|m| {
                    let enabled = accounts
                        .iter()
                        .find(|a| a.id == m.account)
                        .is_some_and(|a| {
                            a.data.enabled
                                && a.data.plan == pool.plan
                                && a.data.provider == pool.provider
                        });
                    let status = health.iter().find(|s| s.id == m.account);
                    Routing::of(status, true, enabled, at) == Routing::Ready
                })
                .count(),
        )
    };
    let kind_of = |id: &str| providers.iter().find(|p| p.id == id).map(|p| p.data.kind);
    let pools = pools::choices()
        .await?
        .into_iter()
        .map(|pool| {
            let plan = pool.data.plan.label();
            let name = pool.data.name.clone().unwrap_or_else(|| pool.id.clone());
            Destination {
                kind: kind_of(&pool.data.provider),
                base_url: None,
                ready: ready(&pool.data),
                members: pool.data.members.len(),
                fallback: pool.data.fallback.clone(),
                enabled: true,
                choice: Choice::new(pool.id.clone(), name).hint(format!(
                    "{plan} · {}",
                    bochi_ai_webui_format::count(
                        pool.data.members.len() as i64,
                        "account",
                        "accounts"
                    )
                )),
                provider: pool.data.provider,
            }
        })
        .collect();
    let providers = providers
        .iter()
        .map(|p| Destination {
            choice: Choice::new(
                p.id.clone(),
                p.data.name.clone().unwrap_or_else(|| p.id.clone()),
            )
            .hint(p.id.clone()),
            provider: p.id.clone(),
            kind: Some(p.data.kind),
            base_url: p.data.base_url.clone(),
            ready: None,
            members: 0,
            fallback: None,
            enabled: p.data.enabled,
        })
        .collect();
    Ok(Destinations {
        providers,
        pools,
        loaded: true,
    })
}

pub(crate) async fn teams() -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::teams()
        .await?
        .into_iter()
        .filter(|team| !team.data.blocked)
        .map(|team| Choice::new(team.id.clone(), team.data.name).hint(team.id))
        .collect())
}

#[cfg(test)]
mod tests;
