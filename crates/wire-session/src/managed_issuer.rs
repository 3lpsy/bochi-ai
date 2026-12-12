use crate::OidcIssuerConfigData;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OidcIssuerStateData {
    pub incarnation: String,
    pub version: i64,
    pub config: OidcIssuerConfigData,
    pub client_secret_configured: bool,
}
impl bochi_ai_wire_meta::ResponsableData for OidcIssuerStateData {}

#[derive(Serialize, Deserialize, validator::Validate)]
#[serde(deny_unknown_fields)]
pub struct OidcIssuerStoreData {
    #[validate(range(min = 0))]
    pub version: i64,
    pub config: OidcIssuerConfigData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 16384))]
    pub client_secret: Option<String>,
}
