use crate::validation::validate_configuration;
use crate::{ProviderAuth, ProviderKind};
use bochi_ai_wire_meta::{validate_catalog_id, validate_label};
use serde::{Deserialize, Serialize};
use validator::Validate;

fn is_enabled_by_default() -> bool {
    true
}
#[derive(Clone, Debug, Serialize, Deserialize, Validate)]
#[validate(schema(function = "validate_configuration"))]
#[serde(deny_unknown_fields)]
pub struct ProviderConfigData {
    #[validate(custom(function = "validate_label"))]
    pub name: Option<String>,
    pub kind: ProviderKind,
    pub base_url: Option<String>,
    #[serde(default = "is_enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub auth: ProviderAuth,
    #[serde(default)]
    pub metered: bool,
    #[validate(custom(function = "validate_catalog_id"))]
    pub oauth_client_id: Option<String>,
    pub redirect_uri: Option<String>,
}
impl bochi_ai_wire_meta::RecordFields for ProviderConfigData {}
