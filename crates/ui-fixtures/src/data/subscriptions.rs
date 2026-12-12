use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::{
    PlanSource, PoolMovesData, QuotaWindowData, SubscriptionAccountConfigData,
    SubscriptionAccountData, SubscriptionAccountSavedData, SubscriptionConnectData,
    SubscriptionConnectStatusData, SubscriptionConnectedData, SubscriptionHealthData,
    SubscriptionStatusData,
};

use super::common::{CLOCK_EPOCH_MS, record};
use super::interactions::SAMPLE_EMPTY_POOL_ID;
use super::models::SAMPLE_POOL_ID;

pub const SAMPLE_ACCOUNT_ID: &str = "claude-max-ada";
pub const SAMPLE_UNPOOLED_ACCOUNT_ID: &str = "claude-pro-unpooled";

pub fn subscriptions() -> Vec<SubscriptionAccountData> {
    vec![
        subscription_detail(),
        record(
            "claude-max-grace",
            1,
            SubscriptionAccountConfigData {
                name: Some("Claude Max (Grace)".to_owned()),
                provider: "claude-subscription".to_owned(),
                plan: SubscriptionPlan::Max20x,
                enabled: true,
                email: Some("grace@example.com".to_owned()),
            },
        ),
        record(
            "codex-pro-main",
            1,
            SubscriptionAccountConfigData {
                name: Some("ChatGPT Pro (Ops)".to_owned()),
                provider: "codex-subscription".to_owned(),
                plan: SubscriptionPlan::Pro,
                enabled: true,
                email: Some("ops@example.com".to_owned()),
            },
        ),
    ]
}

pub fn subscription_detail() -> SubscriptionAccountData {
    record(
        SAMPLE_ACCOUNT_ID,
        2,
        SubscriptionAccountConfigData {
            name: Some("Claude Max (Ada)".to_owned()),
            provider: "claude-subscription".to_owned(),
            plan: SubscriptionPlan::Max20x,
            enabled: true,
            email: Some("ada@example.com".to_owned()),
        },
    )
}

pub fn subscription_status() -> Vec<SubscriptionStatusData> {
    let now_s = CLOCK_EPOCH_MS / 1_000;
    vec![
        SubscriptionStatusData {
            id: SAMPLE_ACCOUNT_ID.to_owned(),
            windows: vec![
                QuotaWindowData {
                    label: "5-hour".to_owned(),
                    remaining_percent: 64.0,
                    reset_at: now_s + 7_800,
                    model_family: None,
                },
                QuotaWindowData {
                    label: "Weekly".to_owned(),
                    remaining_percent: 81.0,
                    reset_at: now_s + 367_200,
                    model_family: None,
                },
            ],
            has_credential: true,
            needs_sign_in: false,
            last_error: None,
            health: Some(SubscriptionHealthData {
                expires_at: Some(now_s + 1_209_600),
                checked_at: Some(now_s - 180),
                cooldown_until: 0,
                refresh_alert: false,
                expiry_warning: false,
            }),
        },
        SubscriptionStatusData {
            id: "claude-max-grace".to_owned(),
            windows: vec![QuotaWindowData {
                label: "5-hour".to_owned(),
                remaining_percent: 3.0,
                reset_at: now_s + 2_820,
                model_family: None,
            }],
            has_credential: true,
            needs_sign_in: false,
            last_error: Some("Rate limit cooldown".to_owned()),
            health: Some(SubscriptionHealthData {
                expires_at: Some(now_s + 864_000),
                checked_at: Some(now_s - 120),
                cooldown_until: now_s + 2_820,
                refresh_alert: false,
                expiry_warning: false,
            }),
        },
    ]
}

pub fn subscription_connect() -> SubscriptionConnectData {
    let now_s = CLOCK_EPOCH_MS / 1_000;
    SubscriptionConnectData {
        state: "connect-state-fixture-01".to_owned(),
        provider: "claude-subscription".to_owned(),
        authorization_url:
            "https://auth.example.com/oauth/authorize?state=connect-state-fixture-01".to_owned(),
        redirect_uri: "http://localhost:54545/callback".to_owned(),
        expires_at: now_s + 900,
    }
}

pub fn unpooled_subscription() -> SubscriptionAccountData {
    record(
        SAMPLE_UNPOOLED_ACCOUNT_ID,
        1,
        SubscriptionAccountConfigData {
            name: Some("Claude Pro (Staging)".to_owned()),
            provider: "claude-subscription".to_owned(),
            plan: SubscriptionPlan::Pro,
            enabled: true,
            email: Some("staging@example.com".to_owned()),
        },
    )
}

pub fn subscription_connect_pending() -> SubscriptionConnectStatusData {
    SubscriptionConnectStatusData::Pending {
        expires_at: (CLOCK_EPOCH_MS / 1_000) + 900,
    }
}

fn plan_change_moves() -> PoolMovesData {
    PoolMovesData {
        left_pools: vec![SAMPLE_POOL_ID.to_owned()],
        joined_pool: Some(SAMPLE_EMPTY_POOL_ID.to_owned()),
        stranded_models: Vec::new(),
        fallback_models: vec!["claude-opus-5-5".to_owned()],
        missing_pool: false,
    }
}

pub fn subscription_reauth_plan_changed() -> SubscriptionConnectedData {
    SubscriptionConnectedData {
        account: SAMPLE_ACCOUNT_ID.to_owned(),
        provider: "claude-subscription".to_owned(),
        created: false,
        email: Some("ada@example.com".to_owned()),
        plan: SubscriptionPlan::Pro,
        plan_source: PlanSource::Detected,
        previous_plan: Some(SubscriptionPlan::Max20x),
        pool_moves: plan_change_moves(),
        expires_at: Some((CLOCK_EPOCH_MS / 1_000) + 1_209_600),
    }
}

pub fn subscription_edit_plan_changed() -> SubscriptionAccountSavedData {
    SubscriptionAccountSavedData {
        account: record(
            SAMPLE_ACCOUNT_ID,
            3,
            SubscriptionAccountConfigData {
                name: Some("Claude Max (Ada)".to_owned()),
                provider: "claude-subscription".to_owned(),
                plan: SubscriptionPlan::Pro,
                enabled: true,
                email: Some("ada@example.com".to_owned()),
            },
        ),
        pool_moves: plan_change_moves(),
    }
}
