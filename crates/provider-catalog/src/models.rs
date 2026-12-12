use bochi_ai_wire_providers::{ProviderKind, ProviderModelData};

// Current Claude models and their limits, from Anthropic's model table (claude-api skill, cached
// 2026-11-03). Used only when no signed-in account can read the live listing.
const CLAUDE: &[(&str, &str)] = &[
    ("claude-fable-5-2", "Claude Fable 5.2"),
    ("claude-opus-5-5", "Claude Opus 5.5"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
    ("claude-haiku-5-5", "Claude Haiku 5.5"),
];

// Codex serves only through the ChatGPT backend, which has no listing Bochi can read. IDs, names
// and limits over ChatGPT sign-in are CLIProxyAPI's Plus and Team blocks, the smallest of the paid
// plans (Pro allows 921K on GPT-5.6), from
// https://github.com/router-for-me/CLIProxyAPI/blob/40e57c5e8033560e85da10956e485ddae093591f/internal/registry/models/models.json
// (`codex-plus`; `context_length`, `max_completion_tokens`), read 2026-12-05.
const CODEX: &[(&str, &str, u32)] = &[
    ("gpt-6.2-astra", "GPT-6.2 Astra", 272_000),
    ("gpt-6.2-sol", "GPT-6.2 Sol", 500_000),
    ("gpt-6-astra", "GPT-6 Astra", 272_000),
    ("gpt-6-sol", "GPT-6 Sol", 272_000),
    ("gpt-6.1-sol", "GPT-6.1 Sol", 272_000),
    ("gpt-6.1-terra", "GPT-6.1 Terra", 500_000),
    ("gpt-6-luna", "GPT-6 Luna", 272_000),
    ("gpt-6-chat-thinking", "GPT-6 Chat Thinking", 272_000),
    ("gpt-5.6-sol", "GPT-5.6 Sol", 372_000),
    ("gpt-5.6-terra", "GPT-5.6 Terra", 372_000),
    ("gpt-5.6-luna", "GPT-5.6 Luna", 372_000),
];
const CODEX_OUTPUT: u32 = 128_000;

// Used only until a signed-in account answers `fetchAvailableModels`. IDs, names and limits are
// CLIProxyAPI's `antigravity` block, read 2026-12-06 from
// https://github.com/router-for-me/CLIProxyAPI/blob/925a45feffcf925e6dc92bbea1c25421d8a07074/internal/registry/models/models.json
// (`context_length`, `max_completion_tokens`); the names match https://antigravity.google/docs/models.
const ANTIGRAVITY: &[(&str, &str, u32, u32)] = &[
    ("gemini-4-neon-xhigh", "Gemini 4 Neon", 1_048_576, 65_536),
    ("gemini-4-carbon-high", "Gemini 4 Carbon", 1_048_576, 65_536),
    (
        "gemini-4-hydrogen-xhigh",
        "Gemini 4 Hydrogen",
        1_048_576,
        65_536,
    ),
    ("gemini-4-argon-high", "Gemini 4 Argon", 1_048_576, 65_536),
    (
        "gemini-3.8-flash-high",
        "Gemini 3.8 Flash",
        1_048_576,
        65_536,
    ),
    (
        "claude-opus-5-5-high",
        "Claude Opus 5.5 (High)",
        1_000_000,
        128_000,
    ),
    (
        "claude-sonnet-5-5-high",
        "Claude Sonnet 5.5 (High)",
        1_000_000,
        128_000,
    ),
];

/// The models a subscription kind serves when its provider cannot be asked.
pub fn built_in_models(kind: ProviderKind) -> Vec<ProviderModelData> {
    match kind {
        ProviderKind::Claude => CLAUDE
            .iter()
            .map(|(id, name)| ProviderModelData {
                id: (*id).into(),
                display_name: Some((*name).into()),
                max_input_tokens: Some(1_000_000),
                max_output_tokens: Some(128_000),
            })
            .collect(),
        ProviderKind::Codex => CODEX
            .iter()
            .map(|(id, name, context)| ProviderModelData {
                id: (*id).into(),
                display_name: Some((*name).into()),
                max_input_tokens: Some(*context),
                max_output_tokens: Some(CODEX_OUTPUT),
            })
            .collect(),
        ProviderKind::Antigravity => ANTIGRAVITY
            .iter()
            .map(|(id, name, context, output)| ProviderModelData {
                id: (*id).into(),
                display_name: Some((*name).into()),
                max_input_tokens: Some(*context),
                max_output_tokens: Some(*output),
            })
            .collect(),
        ProviderKind::Compatible => Vec::new(),
    }
}
