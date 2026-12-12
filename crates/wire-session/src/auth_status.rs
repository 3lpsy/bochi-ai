use serde::{Deserialize, Serialize};

/// `GET /api/auth/status`, public: what the sign-in page offers. It carries no configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthStatusData {
    /// Sign-in through the identity provider can start: enabled, with a stored client secret.
    pub oidc_enabled: bool,
    /// No mapping can grant gateway admin through OIDC, so only the bootstrap token can.
    pub bootstrap_required: bool,
    /// The identity provider's name for the sign-in button, present while OIDC sign-in works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_name: Option<String>,
}
impl bochi_ai_wire_meta::ResponsableData for AuthStatusData {}
