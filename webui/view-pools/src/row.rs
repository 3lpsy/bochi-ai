use super::labels::{plan_label, strategy_label};
use super::lookups::ProviderInfo;
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_pools::SubscriptionPoolData;
use std::collections::BTreeMap;

/// Everything one pool row shows, resolved before rendering.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PoolRow {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub provider_id: String,
    pub provider: String,
    pub plan: &'static str,
    pub strategy: &'static str,
    pub members: usize,
    pub fallback: Option<String>,
}

impl TableRow for PoolRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl PoolRow {
    pub(crate) fn new(
        record: SubscriptionPoolData,
        providers: &BTreeMap<String, ProviderInfo>,
    ) -> Self {
        let pool = record.data;
        Self {
            name: pool.name.unwrap_or_else(|| record.id.clone()),
            provider: providers
                .get(&pool.provider)
                .map_or_else(|| pool.provider.clone(), |p| p.name.clone()),
            provider_id: pool.provider,
            plan: plan_label(pool.plan.name()),
            strategy: strategy_label(pool.strategy),
            members: pool.members.len(),
            fallback: pool
                .fallback
                .map(|f| providers.get(&f).map_or(f, |p| p.name.clone())),
            version: record.version,
            id: record.id,
        }
    }
}
