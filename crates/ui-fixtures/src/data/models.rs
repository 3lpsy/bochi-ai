use bochi_ai_wire_models::{
    ModelCapability, ModelDeploymentConfigData, ModelDeploymentData, ModelPresetData,
};
use bochi_ai_wire_policy::{TeamPolicyConfigData, TeamPolicyData};
use bochi_ai_wire_pools::{
    PoolMemberData, PoolPreviewData, PoolStrategy, StaleQuotaPolicy, SubscriptionPoolConfigData,
    SubscriptionPoolData,
};
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};

use super::common::record;
use super::providers::SAMPLE_PROVIDER_ID;
use super::subscriptions::SAMPLE_ACCOUNT_ID;

pub const SAMPLE_POOL_ID: &str = "claude-max-20x";
pub const SAMPLE_MODEL_ID: &str = "claude-opus-5-5";
pub const SAMPLE_POLICY_ID: &str = "engineering";

pub fn pools() -> Vec<SubscriptionPoolData> {
    vec![
        pool_detail(),
        record(
            "codex-pro",
            1,
            SubscriptionPoolConfigData {
                name: Some("ChatGPT Pro".to_owned()),
                provider: "codex-subscription".to_owned(),
                plan: SubscriptionPlan::Pro,
                members: vec![PoolMemberData {
                    account: "codex-pro-main".to_owned(),
                    weight: 3,
                }],
                strategy: PoolStrategy::WeightedRoundRobin,
                reserve_percent: 5,
                stale: StaleQuotaPolicy::LastResort,
                affinity: true,
                fallback: None,
                max_age_seconds: 1_800,
            },
        ),
    ]
}

pub fn pool_detail() -> SubscriptionPoolData {
    record(
        SAMPLE_POOL_ID,
        2,
        SubscriptionPoolConfigData {
            name: Some("Claude Max 20x".to_owned()),
            provider: "claude-subscription".to_owned(),
            plan: SubscriptionPlan::Max20x,
            members: vec![
                PoolMemberData {
                    account: SAMPLE_ACCOUNT_ID.to_owned(),
                    weight: 1,
                },
                PoolMemberData {
                    account: "claude-max-grace".to_owned(),
                    weight: 1,
                },
            ],
            strategy: PoolStrategy::MostRemaining,
            reserve_percent: 10,
            stale: StaleQuotaPolicy::Exclude,
            affinity: true,
            fallback: Some(SAMPLE_PROVIDER_ID.to_owned()),
            max_age_seconds: 1_800,
        },
    )
}

pub fn pool_preview() -> PoolPreviewData {
    PoolPreviewData {
        account: Some(SAMPLE_ACCOUNT_ID.to_owned()),
        metered: false,
        decisions: vec![
            "Skipped claude-max-grace: cooling down".to_owned(),
            "Selected claude-max-ada: 64% remaining in 5-hour window".to_owned(),
        ],
    }
}

pub fn models() -> Vec<ModelDeploymentData> {
    vec![
        model_detail(),
        record(
            "claude-sonnet-5-5",
            1,
            ModelDeploymentConfigData {
                target: "provider:anthropic".to_owned(),
                upstream_model: "claude-sonnet-5-5".to_owned(),
                input_micros_per_million: 2_000_000,
                output_micros_per_million: 10_000_000,
                cached_input_micros_per_million: Some(200_000),
                long_context: None,
                request_micros: 0,
                max_input_tokens: 1_000_000,
                max_output_tokens: 128_000,
                timeout_seconds: 120,
                enabled: true,
                full_request_logging: Some(true),
                full_request_archive_days: None,
                full_request_prune_days: None,
                resource_team: None,
                capabilities: vec![ModelCapability::Vision, ModelCapability::Tools],
            },
        ),
        record(
            "qwen3.8-27b",
            1,
            ModelDeploymentConfigData {
                target: "provider:local-models".to_owned(),
                upstream_model: "qwen3.8-27b".to_owned(),
                input_micros_per_million: 0,
                output_micros_per_million: 0,
                cached_input_micros_per_million: None,
                long_context: None,
                request_micros: 0,
                max_input_tokens: 262_144,
                max_output_tokens: 32_768,
                timeout_seconds: 180,
                enabled: true,
                full_request_logging: None,
                full_request_archive_days: None,
                full_request_prune_days: None,
                resource_team: None,
                capabilities: vec![ModelCapability::Tools],
            },
        ),
    ]
}

pub fn model_detail() -> ModelDeploymentData {
    record(
        SAMPLE_MODEL_ID,
        2,
        ModelDeploymentConfigData {
            target: "pool:claude-max-20x".to_owned(),
            upstream_model: "claude-opus-5-5".to_owned(),
            input_micros_per_million: 0,
            output_micros_per_million: 0,
            cached_input_micros_per_million: None,
            long_context: None,
            request_micros: 0,
            max_input_tokens: 1_000_000,
            max_output_tokens: 128_000,
            timeout_seconds: 180,
            enabled: true,
            full_request_logging: Some(true),
            full_request_archive_days: Some(7),
            full_request_prune_days: Some(30),
            resource_team: None,
            capabilities: vec![
                ModelCapability::Vision,
                ModelCapability::Tools,
                ModelCapability::Reasoning,
            ],
        },
    )
}

pub fn model_presets() -> Vec<ModelPresetData> {
    vec![ModelPresetData {
        id: "claude-sonnet-5-5".to_owned(),
        name: "Claude Sonnet 5.5".to_owned(),
        vendor: "Anthropic".to_owned(),
        upstream_model: "claude-sonnet-5-5".to_owned(),
        provider_kinds: vec![ProviderKind::Claude, ProviderKind::Compatible],
        max_input_tokens: 1_000_000,
        max_output_tokens: 128_000,
        timeout_seconds: 120,
        input_micros_per_million: 2_000_000,
        output_micros_per_million: 10_000_000,
        cached_input_micros_per_million: Some(200_000),
        long_context: None,
        capabilities: vec![ModelCapability::Vision, ModelCapability::Tools],
        source: "Anthropic pricing".to_owned(),
        source_url: "https://www.anthropic.com/pricing".to_owned(),
        routes: vec!["claude".to_owned(), "anthropic".to_owned()],
        verified_at: "2026-12-01".to_owned(),
        note: None,
    }]
}

pub fn policies() -> Vec<TeamPolicyData> {
    vec![
        policy_detail(),
        record(
            "product",
            1,
            TeamPolicyConfigData {
                rpm: Some(60),
                tpm: Some(100_000),
                concurrency: Some(8),
                retries: 1,
                allow_hosted: true,
                guard_credentials: true,
            },
        ),
    ]
}

pub fn policy_detail() -> TeamPolicyData {
    record(
        SAMPLE_POLICY_ID,
        2,
        TeamPolicyConfigData {
            rpm: Some(120),
            tpm: Some(250_000),
            concurrency: Some(16),
            retries: 2,
            allow_hosted: true,
            guard_credentials: true,
        },
    )
}
