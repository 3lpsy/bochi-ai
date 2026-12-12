use super::{
    lookups::{Destinations, Health},
    target::Target,
};
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_models::{ModelDeploymentConfigData, ModelDeploymentData};

/// Everything one model row shows, with the target's name resolved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModelRow {
    pub id: String,
    pub version: i64,
    pub target: Option<Target>,
    pub target_name: String,
    pub health: Health,
    pub model: ModelDeploymentConfigData,
}

impl TableRow for ModelRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl ModelRow {
    pub(crate) fn new(record: ModelDeploymentData, names: &Destinations) -> Self {
        let target = Target::parse(&record.data.target);
        Self {
            health: names.health(
                target.as_ref(),
                record.data.enabled,
                super::lookups::is_priced(&record.data),
            ),
            target_name: target
                .as_ref()
                .map_or_else(|| record.data.target.clone(), |t| names.name(t)),
            target,
            id: record.id,
            version: record.version,
            model: record.data,
        }
    }
    pub(crate) fn is_covered(&self) -> bool {
        self.target.as_ref().is_some_and(Target::is_covered)
    }
}
