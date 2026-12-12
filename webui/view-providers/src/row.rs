use super::labels::{access_label, catalog_label};
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_providers::{ProviderCatalogEntryData, ProviderData, ProviderKind};

/// Everything one provider row shows, resolved before rendering.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProviderRow {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub kind: ProviderKind,
    pub catalog: String,
    pub base_url: Option<String>,
    pub access: &'static str,
    pub has_key: bool,
    pub metered: bool,
    pub enabled: bool,
}

impl TableRow for ProviderRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl ProviderRow {
    pub(crate) fn new(record: ProviderData, catalog: &[ProviderCatalogEntryData]) -> Self {
        let p = &record.data;
        Self {
            name: p.name.clone().unwrap_or_else(|| record.id.clone()),
            kind: p.kind,
            catalog: catalog_label(p, catalog),
            base_url: p.base_url.clone(),
            access: access_label(p.kind, p.auth),
            has_key: access_label(p.kind, p.auth) == "API key",
            metered: p.metered,
            enabled: p.enabled,
            version: record.version,
            id: record.id,
        }
    }
}
