use bochi_ai_wire_providers::ProviderKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenEncoding {
    /// A JSON body that also echoes `state`.
    JsonWithState,
    Form,
}

/// The public OAuth client of a provider's own CLI. Subscriptions sign in through it, as the
/// CLI does, so the operator never registers or types one.
#[derive(Debug)]
pub struct OAuthClient {
    pub client_id: &'static str,
    /// Google issues its installed-app clients a secret that the app ships and the token
    /// endpoint requires; it authenticates nothing.
    pub client_secret: Option<&'static str>,
    pub authorize: &'static str,
    pub token: &'static str,
    pub redirect_uri: &'static str,
    pub scopes: &'static str,
    pub extra_authorize: &'static [(&'static str, &'static str)],
    pub token_encoding: TokenEncoding,
}

// Claude Code's client, with the parameters its own login sends.
static CLAUDE: OAuthClient = OAuthClient {
    client_id: "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
    client_secret: None,
    authorize: "https://claude.ai/oauth/authorize",
    token: "https://platform.claude.com/v1/oauth/token",
    redirect_uri: "http://localhost:54545/callback",
    scopes: "user:profile user:inference",
    extra_authorize: &[("code", "true")],
    token_encoding: TokenEncoding::JsonWithState,
};

// The Codex CLI's client. The extra flags put the ChatGPT plan and organizations in the ID token.
static CODEX: OAuthClient = OAuthClient {
    client_id: "app_EMoamEEZ73f0CkXaXp7hrann",
    client_secret: None,
    authorize: "https://auth.openai.com/oauth/authorize",
    token: "https://auth.openai.com/oauth/token",
    redirect_uri: "http://localhost:1455/auth/callback",
    scopes: "openid profile email offline_access",
    extra_authorize: &[
        ("prompt", "login"),
        ("id_token_add_organizations", "true"),
        ("codex_cli_simplified_flow", "true"),
    ],
    token_encoding: TokenEncoding::Form,
};

// Antigravity's installed-app client, as CLIProxyAPI signs in with it:
// https://github.com/router-for-me/CLIProxyAPI/blob/925a45feffcf925e6dc92bbea1c25421d8a07074/internal/auth/antigravity/constants.go
// `access_type=offline` with `prompt=consent` makes Google return a refresh token every time.
static ANTIGRAVITY: OAuthClient = OAuthClient {
    client_id: "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com",
    client_secret: Some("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"),
    authorize: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    redirect_uri: "http://localhost:51121/oauth-callback",
    scopes: "https://www.googleapis.com/auth/cloud-platform \
https://www.googleapis.com/auth/userinfo.email \
https://www.googleapis.com/auth/userinfo.profile \
https://www.googleapis.com/auth/aicode \
https://www.googleapis.com/auth/cclog \
https://www.googleapis.com/auth/experimentsandconfigs",
    extra_authorize: &[("access_type", "offline"), ("prompt", "consent")],
    token_encoding: TokenEncoding::Form,
};

pub fn oauth_client(kind: ProviderKind) -> Option<&'static OAuthClient> {
    match kind {
        ProviderKind::Claude => Some(&CLAUDE),
        ProviderKind::Codex => Some(&CODEX),
        ProviderKind::Antigravity => Some(&ANTIGRAVITY),
        ProviderKind::Compatible => None,
    }
}
