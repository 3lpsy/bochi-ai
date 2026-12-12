use crate::ConsoleRole;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcGroupMappingData {
    pub group: String,
    pub role: ConsoleRole,
    pub team_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcIssuerConfigData {
    pub enabled: bool,
    /// Names the provider on the sign-in button, such as "Zitadel".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub issuer: String,
    pub client_id: String,
    pub groups_claim: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zitadel_organization_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_pem: Option<String>,
    #[serde(default = "scopes")]
    pub scopes: String,
    #[serde(default)]
    pub mappings: Vec<OidcGroupMappingData>,
}
fn scopes() -> String {
    "openid profile groups".into()
}
impl Default for OidcIssuerConfigData {
    fn default() -> Self {
        Self {
            enabled: false,
            display_name: None,
            issuer: String::new(),
            client_id: String::new(),
            groups_claim: "groups".into(),
            zitadel_organization_id: None,
            ca_pem: None,
            scopes: scopes(),
            mappings: Vec::new(),
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct OidcIssuerConfigUpdateData {
    #[serde(flatten)]
    pub config: OidcIssuerConfigData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcMappingPreviewRequestData {
    pub groups: Vec<String>,
    pub user_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OidcMappingPreviewData {
    pub matched: bool,
    pub role: Option<ConsoleRole>,
    pub team_id: Option<String>,
    pub group: Option<String>,
}

impl bochi_ai_wire_meta::ResponsableData for OidcIssuerConfigData {}
impl bochi_ai_wire_meta::ResponsableData for OidcMappingPreviewData {}
