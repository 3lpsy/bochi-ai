use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Compatible,
    Codex,
    Claude,
    Antigravity,
}
impl ProviderKind {
    pub const NAMES: &[&str] = &[
        Self::Compatible.name(),
        Self::Codex.name(),
        Self::Claude.name(),
        Self::Antigravity.name(),
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Compatible => "compatible",
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Antigravity => "antigravity",
        }
    }
    /// A kind whose accounts sign in with a consumer plan through the vendor's own client.
    pub const fn is_subscription(self) -> bool {
        !matches!(self, Self::Compatible)
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderAuth {
    #[default]
    None,
    Bearer,
    AnthropicApiKey,
    GoogleApiKey,
}
impl ProviderAuth {
    pub const NAMES: &[&str] = &["none", "bearer", "anthropic_api_key", "google_api_key"];
}
