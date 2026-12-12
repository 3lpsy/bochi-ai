use bochi_ai_wire_meta::CredentialStateData;
use bochi_ai_wire_providers::{
    PlanOptionData, ProviderAuth, ProviderAuthStyle, ProviderCatalogEntryData, ProviderConfigData,
    ProviderData, ProviderKind, ProviderModelData, ProviderModelSource, ProviderModelsData,
    ProviderSignInData, SubscriptionPlan,
};

use super::common::record;

pub const SAMPLE_PROVIDER_ID: &str = "anthropic";

const PASTE_HINT: &str = "After signing in, your browser lands on a localhost page that fails to load. \
Copy its address and paste it here.";

pub fn providers() -> Vec<ProviderData> {
    vec![
        provider_detail(),
        record(
            "claude-subscription",
            1,
            ProviderConfigData {
                name: Some("Claude subscription".to_owned()),
                kind: ProviderKind::Claude,
                base_url: None,
                enabled: true,
                auth: ProviderAuth::None,
                metered: false,
                oauth_client_id: None,
                redirect_uri: None,
            },
        ),
        record(
            "codex-subscription",
            1,
            ProviderConfigData {
                name: Some("ChatGPT subscription".to_owned()),
                kind: ProviderKind::Codex,
                base_url: None,
                enabled: true,
                auth: ProviderAuth::None,
                metered: false,
                oauth_client_id: None,
                redirect_uri: None,
            },
        ),
        record(
            "local-models",
            1,
            ProviderConfigData {
                name: Some("Local models".to_owned()),
                kind: ProviderKind::Compatible,
                base_url: Some("https://local-models.example/v1".to_owned()),
                enabled: true,
                auth: ProviderAuth::None,
                metered: false,
                oauth_client_id: None,
                redirect_uri: None,
            },
        ),
    ]
}

pub fn provider_detail() -> ProviderData {
    record(
        SAMPLE_PROVIDER_ID,
        2,
        ProviderConfigData {
            name: Some("Anthropic API".to_owned()),
            kind: ProviderKind::Compatible,
            base_url: Some("https://api.anthropic.com/v1".to_owned()),
            enabled: true,
            auth: ProviderAuth::AnthropicApiKey,
            metered: true,
            oauth_client_id: None,
            redirect_uri: None,
        },
    )
}

pub fn provider_credential() -> CredentialStateData {
    CredentialStateData {
        configured: true,
        generation: "a".repeat(64),
    }
}

pub fn provider_models() -> ProviderModelsData {
    ProviderModelsData {
        source: ProviderModelSource::Catalog,
        models: vec![
            ProviderModelData {
                id: "claude-opus-5-5".to_owned(),
                display_name: Some("Claude Opus 5.5".to_owned()),
                max_input_tokens: Some(1_000_000),
                max_output_tokens: Some(128_000),
            },
            ProviderModelData {
                id: "claude-sonnet-5-5".to_owned(),
                display_name: Some("Claude Sonnet 5.5".to_owned()),
                max_input_tokens: Some(1_000_000),
                max_output_tokens: Some(128_000),
            },
            ProviderModelData {
                id: "claude-haiku-5-5".to_owned(),
                display_name: Some("Claude Haiku 5.5".to_owned()),
                max_input_tokens: Some(200_000),
                max_output_tokens: Some(64_000),
            },
        ],
    }
}

pub fn provider_catalog() -> Vec<ProviderCatalogEntryData> {
    vec![
        ProviderCatalogEntryData {
            id: "claude".to_owned(),
            kind: ProviderKind::Claude,
            name: "Claude subscription".to_owned(),
            description: "Sign in with a Claude Pro, Max, Team or Enterprise plan.".to_owned(),
            auth_style: ProviderAuthStyle::Subscription,
            auth: ProviderAuth::None,
            base_url: None,
            base_url_template: None,
            base_url_required: false,
            metered: false,
            lists_models: true,
            plans: vec![
                PlanOptionData {
                    plan: SubscriptionPlan::Pro,
                    label: "Pro".to_owned(),
                },
                PlanOptionData {
                    plan: SubscriptionPlan::Max20x,
                    label: "Max 20x".to_owned(),
                },
            ],
            sign_in: Some(ProviderSignInData {
                redirect_uri: "http://localhost:54545/callback".to_owned(),
                paste_hint: PASTE_HINT.to_owned(),
                credential_file: Some("~/.claude/.credentials.json".to_owned()),
                caution: None,
            }),
        },
        ProviderCatalogEntryData {
            id: "codex".to_owned(),
            kind: ProviderKind::Codex,
            name: "ChatGPT subscription".to_owned(),
            description: "Sign in with a ChatGPT plan to use Codex models.".to_owned(),
            auth_style: ProviderAuthStyle::Subscription,
            auth: ProviderAuth::None,
            base_url: None,
            base_url_template: None,
            base_url_required: false,
            metered: false,
            lists_models: true,
            plans: vec![
                PlanOptionData {
                    plan: SubscriptionPlan::Plus,
                    label: "Plus".to_owned(),
                },
                PlanOptionData {
                    plan: SubscriptionPlan::Pro,
                    label: "Pro".to_owned(),
                },
            ],
            sign_in: Some(ProviderSignInData {
                redirect_uri: "http://localhost:1455/auth/callback".to_owned(),
                paste_hint: PASTE_HINT.to_owned(),
                credential_file: Some("~/.codex/auth.json".to_owned()),
                caution: None,
            }),
        },
        ProviderCatalogEntryData {
            id: "anthropic-api".to_owned(),
            kind: ProviderKind::Compatible,
            name: "Anthropic API".to_owned(),
            description: "Pay per token with an Anthropic API key.".to_owned(),
            auth_style: ProviderAuthStyle::ApiKey,
            auth: ProviderAuth::AnthropicApiKey,
            base_url: Some("https://api.anthropic.com/v1".to_owned()),
            base_url_template: None,
            base_url_required: true,
            metered: true,
            lists_models: true,
            plans: Vec::new(),
            sign_in: None,
        },
        ProviderCatalogEntryData {
            id: "openai-api".to_owned(),
            kind: ProviderKind::Compatible,
            name: "OpenAI API".to_owned(),
            description: "Pay per token with an OpenAI API key.".to_owned(),
            auth_style: ProviderAuthStyle::ApiKey,
            auth: ProviderAuth::Bearer,
            base_url: Some("https://api.openai.com/v1".to_owned()),
            base_url_template: None,
            base_url_required: true,
            metered: true,
            lists_models: true,
            plans: Vec::new(),
            sign_in: None,
        },
        ProviderCatalogEntryData {
            id: "llama-swap".to_owned(),
            kind: ProviderKind::Compatible,
            name: "llama-swap".to_owned(),
            description: "Local models behind llama-swap's OpenAI-compatible HTTPS endpoint."
                .to_owned(),
            auth_style: ProviderAuthStyle::None,
            auth: ProviderAuth::None,
            base_url: None,
            base_url_template: None,
            base_url_required: true,
            metered: false,
            lists_models: true,
            plans: Vec::new(),
            sign_in: None,
        },
    ]
}
