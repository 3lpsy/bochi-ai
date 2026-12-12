use crate::{host::https_host, oauth_client};
use bochi_ai_wire_providers::{
    PlanOptionData, ProviderAuth, ProviderAuthStyle, ProviderCatalogEntryData, ProviderKind,
    ProviderSignInData, SubscriptionPlan,
};

struct Entry {
    id: &'static str,
    kind: ProviderKind,
    name: &'static str,
    description: &'static str,
    auth: ProviderAuth,
    base_url: Option<&'static str>,
    /// The shape of an endpoint that differs per customer, shown as the field's placeholder.
    base_url_template: Option<&'static str>,
    /// Every host the vendor documents for this API, where one entry covers several endpoints.
    hosts: &'static [&'static str],
    metered: bool,
    credential_file: Option<&'static str>,
    /// False where the vendor documents no `GET /models`; the presets routed here stand in.
    lists_models: bool,
    /// What the operator should know before signing in, where the vendor restricts this use.
    caution: Option<&'static str>,
}

// Every built-in client redirects to a localhost address Bochi cannot receive.
const PASTE_HINT: &str = "After signing in, your browser lands on a localhost page that fails to load. \
Copy its address and paste it here.";

const ENTRIES: &[Entry] = &[
    Entry {
        id: "claude",
        kind: ProviderKind::Claude,
        name: "Claude subscription",
        description: "Sign in with a Claude Pro, Max, Team or Enterprise plan.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: Some("~/.claude/.credentials.json"),
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "codex",
        kind: ProviderKind::Codex,
        name: "ChatGPT subscription",
        description: "Sign in with a ChatGPT plan to use Codex models.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: Some("~/.codex/auth.json"),
        lists_models: true,
        caution: None,
    },
    // Clause 6 of https://antigravity.google/terms forbids Antigravity credentials in other software.
    Entry {
        id: "antigravity",
        kind: ProviderKind::Antigravity,
        name: "Google Antigravity",
        description: "Sign in with a Google account to use the Gemini and Claude models of Antigravity.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: None,
        lists_models: true,
        caution: Some(
            "Google's Antigravity terms forbid using its sign-in outside Antigravity, and Google \
suspends Antigravity access on accounts it catches. Connect an account you can afford to lose access on.",
        ),
    },
    Entry {
        id: "anthropic-api",
        kind: ProviderKind::Compatible,
        name: "Anthropic API",
        description: "Pay per token with an Anthropic API key.",
        auth: ProviderAuth::AnthropicApiKey,
        base_url: Some("https://api.anthropic.com/v1"),
        base_url_template: None,
        hosts: &[],
        metered: true,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "openai-api",
        kind: ProviderKind::Compatible,
        name: "OpenAI API",
        description: "Pay per token with an OpenAI API key.",
        auth: ProviderAuth::Bearer,
        base_url: Some("https://api.openai.com/v1"),
        base_url_template: None,
        hosts: &[],
        metered: true,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "openrouter",
        kind: ProviderKind::Compatible,
        name: "OpenRouter",
        description: "Many vendors' models behind one OpenRouter key.",
        auth: ProviderAuth::Bearer,
        base_url: Some("https://openrouter.ai/api/v1"),
        base_url_template: None,
        hosts: &[],
        metered: true,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "deepseek",
        kind: ProviderKind::Compatible,
        name: "DeepSeek",
        description: "Pay per token with a DeepSeek API key.",
        auth: ProviderAuth::Bearer,
        base_url: Some("https://api.deepseek.com"),
        base_url_template: None,
        hosts: &[],
        metered: true,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "zai",
        kind: ProviderKind::Compatible,
        name: "Z.ai",
        description: "Pay per token for GLM models with a Z.ai API key, at the general API endpoint, not the Coding Plan endpoint.",
        auth: ProviderAuth::Bearer,
        base_url: Some("https://api.z.ai/api/paas/v4"),
        base_url_template: None,
        // The international host and the mainland one; neither serves a model listing.
        hosts: &["api.z.ai", "open.bigmodel.cn"],
        metered: true,
        credential_file: None,
        lists_models: false,
        caution: None,
    },
    // Model Studio's international endpoint carries the workspace ID in its host name.
    Entry {
        id: "alibaba",
        kind: ProviderKind::Compatible,
        name: "Alibaba Cloud (Qwen)",
        description: "Qwen models through Model Studio. The endpoint carries your workspace ID.",
        auth: ProviderAuth::Bearer,
        base_url: None,
        base_url_template: Some(
            "https://<workspace>.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
        ),
        hosts: &[],
        metered: true,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "llama-swap",
        kind: ProviderKind::Compatible,
        name: "llama-swap",
        description: "Local models behind llama-swap's OpenAI-compatible HTTPS endpoint.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "vllm",
        kind: ProviderKind::Compatible,
        name: "vLLM",
        description: "A vLLM server's OpenAI-compatible HTTPS endpoint, ending in /v1.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "ollama",
        kind: ProviderKind::Compatible,
        name: "Ollama",
        description: "Ollama's OpenAI-compatible endpoint behind HTTPS, ending in /v1.",
        auth: ProviderAuth::None,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
    Entry {
        id: "compatible",
        kind: ProviderKind::Compatible,
        name: "Other OpenAI-compatible",
        description: "Any HTTPS endpoint that serves /v1/models and chat completions.",
        auth: ProviderAuth::Bearer,
        base_url: None,
        base_url_template: None,
        hosts: &[],
        metered: false,
        credential_file: None,
        lists_models: true,
        caution: None,
    },
];

/// Every provider tile, subscriptions first.
pub fn entries() -> Vec<ProviderCatalogEntryData> {
    ENTRIES.iter().map(entry).collect()
}

fn entry(e: &Entry) -> ProviderCatalogEntryData {
    let sign_in = oauth_client(e.kind).map(|client| ProviderSignInData {
        redirect_uri: client.redirect_uri.into(),
        paste_hint: PASTE_HINT.into(),
        credential_file: e.credential_file.map(Into::into),
        caution: e.caution.map(Into::into),
    });
    ProviderCatalogEntryData {
        id: e.id.into(),
        kind: e.kind,
        name: e.name.into(),
        description: e.description.into(),
        auth_style: match (e.kind, e.auth) {
            (kind, _) if kind.is_subscription() => ProviderAuthStyle::Subscription,
            (_, ProviderAuth::None) => ProviderAuthStyle::None,
            _ => ProviderAuthStyle::ApiKey,
        },
        auth: e.auth,
        base_url: e.base_url.map(Into::into),
        base_url_template: e.base_url_template.map(Into::into),
        base_url_required: e.kind == ProviderKind::Compatible,
        metered: e.metered,
        lists_models: e.lists_models,
        plans: SubscriptionPlan::offered_by(e.kind)
            .iter()
            .map(|plan| PlanOptionData {
                plan: *plan,
                label: plan.label().into(),
            })
            .collect(),
        sign_in,
    }
}

/// The catalog entry a provider with this endpoint came from when that vendor documents no
/// model listing, so callers use the entry's presets instead of `GET /models`. Matched on the
/// host, since one vendor serves several paths (general, coding plan) from it.
pub fn unlisted_entry(base_url: &str) -> Option<&'static str> {
    let host = https_host(base_url)?;
    ENTRIES
        .iter()
        .filter(|e| !e.lists_models)
        .find(|e| {
            e.hosts.iter().any(|h| h.eq_ignore_ascii_case(host))
                || e.base_url
                    .and_then(https_host)
                    .is_some_and(|h| h.eq_ignore_ascii_case(host))
        })
        .map(|e| e.id)
}
