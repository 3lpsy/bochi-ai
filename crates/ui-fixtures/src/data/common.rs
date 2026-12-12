use std::collections::BTreeSet;

use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_policy::{GatewaySettingsConfigData, GatewaySettingsData};
use bochi_ai_wire_rum::BrowserRumConfigData;
use bochi_ai_wire_session::{
    AuthStatusData, ConsoleRole, ConsoleSessionData, OidcGroupMappingData, OidcIssuerConfigData,
    OidcMappingPreviewData,
};
use chrono::{DateTime, NaiveDate, Utc};

/// Fixed fixture snapshot timestamp (`2026-12-05T14:20:00Z`), matching `sample-data.json`.
pub const CLOCK_EPOCH_MS: i64 = 1_796_480_400_000;

/// Fixed timestamp offset by `seconds` relative to [`CLOCK_EPOCH_MS`].
pub(crate) fn ts(offset_seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(CLOCK_EPOCH_MS + offset_seconds * 1_000)
        .unwrap_or(DateTime::UNIX_EPOCH)
}

/// Fixed UTC calendar date helper.
pub(crate) fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(NaiveDate::MIN)
}

/// Wraps a record payload with deterministic incarnation and version metadata.
pub(crate) fn record<T>(id: &str, version: i64, data: T) -> RecordData<T> {
    RecordData {
        id: id.to_owned(),
        incarnation: format!("inc-{id}-1"),
        version,
        data,
    }
}

pub fn session() -> ConsoleSessionData {
    ConsoleSessionData {
        user_id: "ada".to_owned(),
        role: ConsoleRole::GatewayAdmin,
        team_id: Some("engineering".to_owned()),
        models: BTreeSet::from([
            "claude-opus-5-5".to_owned(),
            "claude-sonnet-5-5".to_owned(),
            "codex-pro".to_owned(),
            "qwen3.8-27b".to_owned(),
        ]),
    }
}

pub fn member_session() -> ConsoleSessionData {
    ConsoleSessionData {
        user_id: "linus".to_owned(),
        role: ConsoleRole::Member,
        team_id: Some("engineering".to_owned()),
        models: BTreeSet::from(["claude-sonnet-5-5".to_owned(), "qwen3.8-27b".to_owned()]),
    }
}

pub fn team_admin_session() -> ConsoleSessionData {
    ConsoleSessionData {
        user_id: "grace".to_owned(),
        role: ConsoleRole::TeamAdmin,
        team_id: Some("engineering".to_owned()),
        models: BTreeSet::from([
            "claude-opus-5-5".to_owned(),
            "claude-sonnet-5-5".to_owned(),
            "qwen3.8-27b".to_owned(),
        ]),
    }
}

pub fn auth_status() -> AuthStatusData {
    AuthStatusData {
        oidc_enabled: true,
        bootstrap_required: false,
        provider_name: Some("Zitadel".to_owned()),
    }
}

pub fn bootstrap_auth_status() -> AuthStatusData {
    AuthStatusData {
        oidc_enabled: true,
        bootstrap_required: true,
        provider_name: Some("Zitadel".to_owned()),
    }
}

pub fn bootstrap_fresh_auth_status() -> AuthStatusData {
    AuthStatusData {
        oidc_enabled: false,
        bootstrap_required: true,
        provider_name: None,
    }
}

pub fn disabled_oidc_auth_status() -> AuthStatusData {
    AuthStatusData {
        oidc_enabled: false,
        bootstrap_required: false,
        provider_name: None,
    }
}

/// RUM is always off in fixture previews so captures never emit external telemetry.
pub fn rum_config() -> BrowserRumConfigData {
    BrowserRumConfigData {
        user: None,
        rum: None,
    }
}

pub fn oidc_config() -> OidcIssuerConfigData {
    OidcIssuerConfigData {
        enabled: true,
        display_name: Some("Zitadel".to_owned()),
        issuer: "https://idp.example.com".to_owned(),
        client_id: "bochi-console-client".to_owned(),
        groups_claim: "groups".to_owned(),
        zitadel_organization_id: None,
        ca_pem: None,
        scopes: "openid profile email groups".to_owned(),
        mappings: vec![
            OidcGroupMappingData {
                group: "bochi-admins".to_owned(),
                role: ConsoleRole::GatewayAdmin,
                team_id: Some("engineering".to_owned()),
            },
            OidcGroupMappingData {
                group: "product-leads".to_owned(),
                role: ConsoleRole::TeamAdmin,
                team_id: Some("product".to_owned()),
            },
        ],
    }
}

pub fn mapping_preview() -> OidcMappingPreviewData {
    OidcMappingPreviewData {
        matched: true,
        role: Some(ConsoleRole::GatewayAdmin),
        team_id: Some("engineering".to_owned()),
        group: Some("bochi-admins".to_owned()),
    }
}

pub fn mapping_preview_no_match() -> OidcMappingPreviewData {
    OidcMappingPreviewData {
        matched: false,
        role: None,
        team_id: None,
        group: None,
    }
}

pub fn gateway_settings() -> Vec<GatewaySettingsData> {
    vec![record(
        "gateway",
        2,
        GatewaySettingsConfigData {
            full_request_logging: true,
            full_request_archive_days: 7,
            full_request_prune_days: 30,
            request_retention_days: 30,
            usage_retention_days: 365,
            expiry_warning_hours: 48,
            quota_poll_minutes: 15,
            alert_refresh_failure: true,
        },
    )]
}
