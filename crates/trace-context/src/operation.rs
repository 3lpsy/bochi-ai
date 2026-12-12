/// The instrumentation scope of every span this crate starts. The exporter drops any other.
pub const SCOPE: &str = "bochi.explicit";

/// A unit of work worth a span. The list is closed: a span is named by one of these and by
/// nothing a request, a key or a provider supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// A virtual key checked against its hash, team and owner.
    AuthKey,
    /// A console session or the bootstrap token resolved to a principal.
    AuthSession,
    /// The upstream destination of a model chosen, failover included.
    GatewayRoute,
    /// A request's budget hold placed or raised before it is sent.
    UsageReserve,
    /// A request's charge settled with its log row and daily usage total.
    UsageSettle,
    /// A request's captured bodies written to the request log.
    RequestCapture,
    /// One relayed WebSocket session, from upgrade to close.
    GatewaySocket,
    /// Calls to a model upstream, by the kind of endpoint asked.
    ModelChat,
    ModelResponses,
    ModelEmbeddings,
    ModelRequest,
    /// A WebSocket session opened to a model upstream.
    ModelConnect,
    /// Calls to a provider's own APIs, outside inference.
    ProviderModels,
    ProviderProbe,
    ProviderQuota,
    ProviderOnboard,
    ProviderOrganization,
    /// Calls to a subscription's OAuth token endpoint.
    OauthExchange,
    OauthRefresh,
    /// Outbound calls to the console's OpenID provider.
    OidcDiscovery,
    OidcToken,
    OidcUserInfo,
    /// One pass of the subscription monitor over every account.
    WorkerSubscriptions,
    /// One retention sweep over request logs, captures and usage.
    WorkerRetention,
    /// The database brought up to date at start.
    StartupMigrations,
    /// Requests a previous process left open, settled at start.
    StartupRecover,
}

impl Operation {
    pub const ALL: [Self; 26] = [
        Self::AuthKey,
        Self::AuthSession,
        Self::GatewayRoute,
        Self::UsageReserve,
        Self::UsageSettle,
        Self::RequestCapture,
        Self::GatewaySocket,
        Self::ModelChat,
        Self::ModelResponses,
        Self::ModelEmbeddings,
        Self::ModelRequest,
        Self::ModelConnect,
        Self::ProviderModels,
        Self::ProviderProbe,
        Self::ProviderQuota,
        Self::ProviderOnboard,
        Self::ProviderOrganization,
        Self::OauthExchange,
        Self::OauthRefresh,
        Self::OidcDiscovery,
        Self::OidcToken,
        Self::OidcUserInfo,
        Self::WorkerSubscriptions,
        Self::WorkerRetention,
        Self::StartupMigrations,
        Self::StartupRecover,
    ];

    /// The span's name, and the `op` field of the lines logged inside it.
    pub fn name(self) -> &'static str {
        match self {
            Self::AuthKey => "auth.key",
            Self::AuthSession => "auth.session",
            Self::GatewayRoute => "gateway.route",
            Self::UsageReserve => "usage.reserve",
            Self::UsageSettle => "usage.settle",
            Self::RequestCapture => "request_log.capture",
            Self::GatewaySocket => "gateway.socket",
            Self::ModelChat => "model.chat",
            Self::ModelResponses => "model.responses",
            Self::ModelEmbeddings => "model.embeddings",
            Self::ModelRequest => "model.request",
            Self::ModelConnect => "model.connect",
            Self::ProviderModels => "provider.models",
            Self::ProviderProbe => "provider.probe",
            Self::ProviderQuota => "provider.quota",
            Self::ProviderOnboard => "provider.onboard",
            Self::ProviderOrganization => "provider.organization",
            Self::OauthExchange => "oauth.exchange",
            Self::OauthRefresh => "oauth.refresh",
            Self::OidcDiscovery => "oidc.discovery",
            Self::OidcToken => "oidc.token",
            Self::OidcUserInfo => "oidc.userinfo",
            Self::WorkerSubscriptions => "worker.subscriptions",
            Self::WorkerRetention => "worker.retention",
            Self::StartupMigrations => "startup.migrations",
            Self::StartupRecover => "startup.recover",
        }
    }

    /// Whether a span name is one of the vocabulary's.
    pub fn is_name(name: &str) -> bool {
        Self::ALL.iter().any(|operation| operation.name() == name)
    }

    /// The model operation for an inference path, by the kind of endpoint it asks.
    pub fn for_model_path(path: &str) -> Self {
        let action = path.rsplit_once(':').map(|(_, action)| action);
        match (path, action) {
            ("/v1/chat/completions" | "/v1/messages", _) => Self::ModelChat,
            (_, Some("generateContent" | "streamGenerateContent")) => Self::ModelChat,
            ("/v1/responses", _) => Self::ModelResponses,
            ("/v1/embeddings", _) => Self::ModelEmbeddings,
            (_, Some("embedContent" | "batchEmbedContents")) => Self::ModelEmbeddings,
            _ => Self::ModelRequest,
        }
    }

    /// The fixed kind of service a unit calls, where the operation alone decides it. A call
    /// to a provider names the provider's kind with `Unit::with_destination` instead.
    pub fn destination(self) -> Option<&'static str> {
        match self {
            Self::OidcDiscovery | Self::OidcToken | Self::OidcUserInfo => Some("openid"),
            _ => None,
        }
    }

    /// Whether an outbound call answered with `status` was answered as asked. Every call here
    /// asks for a 2xx; a model's own refusal is relayed to the client, not failed.
    pub fn is_answer(self, status: u16) -> bool {
        (200..300).contains(&status)
    }

    /// Whether the unit leaves the process: its span is a client's.
    pub fn is_outbound(self) -> bool {
        let name = self.name();
        ["model.", "provider.", "oauth.", "oidc."]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    }
}

/// The kinds of destination an outbound span may name: the OpenID provider, or a provider
/// of one of the gateway's kinds. Never a host.
pub const DESTINATIONS: [&str; 5] = ["openid", "compatible", "codex", "claude", "antigravity"];
