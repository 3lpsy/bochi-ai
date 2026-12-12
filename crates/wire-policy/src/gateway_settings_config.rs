use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Validate)]
#[serde(default, deny_unknown_fields)]
#[validate(schema(function = "validate_retention"))]
pub struct GatewaySettingsConfigData {
    pub full_request_logging: bool,
    #[validate(range(min = 1, max = 3650))]
    pub full_request_archive_days: u16,
    #[validate(range(min = 1, max = 3650))]
    pub full_request_prune_days: u16,
    #[validate(range(min = 1, max = 3650))]
    pub request_retention_days: u16,
    #[validate(range(min = 1, max = 3650))]
    pub usage_retention_days: u16,
    #[validate(range(min = 1, max = 336))]
    pub expiry_warning_hours: u16,
    #[validate(range(min = 1, max = 240))]
    pub quota_poll_minutes: u16,
    pub alert_refresh_failure: bool,
}
impl Default for GatewaySettingsConfigData {
    fn default() -> Self {
        Self {
            full_request_logging: false,
            full_request_archive_days: 7,
            full_request_prune_days: 30,
            request_retention_days: 30,
            usage_retention_days: 365,
            expiry_warning_hours: 48,
            quota_poll_minutes: 15,
            alert_refresh_failure: true,
        }
    }
}

fn validate_retention(settings: &GatewaySettingsConfigData) -> Result<(), ValidationError> {
    (settings.full_request_archive_days <= settings.full_request_prune_days)
        .then_some(())
        .ok_or_else(|| ValidationError::new("full_request_retention"))
}

impl bochi_ai_wire_meta::RecordFields for GatewaySettingsConfigData {}
