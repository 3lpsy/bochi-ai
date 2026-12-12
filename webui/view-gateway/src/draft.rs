use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::{count_text, parse_count};
use bochi_ai_wire_policy::GatewaySettingsConfigData as Config;

/// The whole-number settings: wire field, lowest and highest value. Ranges match the validators
/// on `GatewaySettingsConfigData`.
const RANGES: [(&str, u16, u16); 6] = [
    ("full_request_archive_days", 1, 3650),
    ("full_request_prune_days", 1, 3650),
    ("request_retention_days", 1, 3650),
    ("usage_retention_days", 1, 3650),
    ("expiry_warning_hours", 1, 336),
    ("quota_poll_minutes", 1, 240),
];

/// The settings form as typed. Numbers stay text so a half-typed value stays on screen.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SettingsDraft {
    pub full_request_logging: bool,
    pub full_request_archive_days: String,
    pub full_request_prune_days: String,
    pub request_retention_days: String,
    pub usage_retention_days: String,
    pub expiry_warning_hours: String,
    pub quota_poll_minutes: String,
    pub alert_refresh_failure: bool,
}

impl From<&Config> for SettingsDraft {
    fn from(config: &Config) -> Self {
        Self {
            full_request_logging: config.full_request_logging,
            full_request_archive_days: count_text(config.full_request_archive_days),
            full_request_prune_days: count_text(config.full_request_prune_days),
            request_retention_days: count_text(config.request_retention_days),
            usage_retention_days: count_text(config.usage_retention_days),
            expiry_warning_hours: count_text(config.expiry_warning_hours),
            quota_poll_minutes: count_text(config.quota_poll_minutes),
            alert_refresh_failure: config.alert_refresh_failure,
        }
    }
}

impl SettingsDraft {
    /// The config to store, or an error under each number outside its range.
    pub(crate) fn check(&self) -> Result<Config, FieldErrors> {
        let texts = [
            &self.full_request_archive_days,
            &self.full_request_prune_days,
            &self.request_retention_days,
            &self.usage_retention_days,
            &self.expiry_warning_hours,
            &self.quota_poll_minutes,
        ];
        let mut errors = FieldErrors::default();
        let mut numbers = [0_u16; RANGES.len()];
        for (index, ((field, min, max), text)) in RANGES.iter().zip(texts).enumerate() {
            match parse_count(text).and_then(|n| u16::try_from(n).ok()) {
                Some(n) if (*min..=*max).contains(&n) => numbers[index] = n,
                _ => errors.insert(*field, format!("Enter a whole number from {min} to {max}.")),
            }
        }
        let [archive, prune, request, usage, expiry, poll] = numbers;
        if archive > prune && prune > 0 {
            errors.insert(
                "full_request_archive_days",
                "Choose an archive age at or before the deletion age.",
            );
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Config {
            full_request_logging: self.full_request_logging,
            full_request_archive_days: archive,
            full_request_prune_days: prune,
            request_retention_days: request,
            usage_retention_days: usage,
            expiry_warning_hours: expiry,
            quota_poll_minutes: poll,
            alert_refresh_failure: self.alert_refresh_failure,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SettingsDraft;
    use bochi_ai_wire_policy::GatewaySettingsConfigData as Config;

    #[test]
    fn values_round_trip_and_ranges_hold() {
        let base = Config::default();
        let mut draft = SettingsDraft::from(&base);
        assert_eq!(draft.check().unwrap(), base);
        draft.request_retention_days = " 42 ".into();
        let config = draft.check().unwrap();
        assert_eq!(config.request_retention_days, 42);
        draft.quota_poll_minutes = "241".into();
        draft.usage_retention_days = "x".into();
        let errors = draft.check().unwrap_err();
        assert!(errors.get("quota_poll_minutes").is_some());
        assert!(errors.get("usage_retention_days").is_some());
        assert!(errors.get("request_retention_days").is_none());
    }
}
