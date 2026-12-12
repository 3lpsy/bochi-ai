use crate::{SubscriptionError, catalog::Result, oauth_config};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_wire_providers::ProviderConfigData;
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

fn random() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A fresh state and verifier for one sign-in.
pub(crate) struct Pkce {
    pub state: String,
    pub verifier: String,
}
impl Pkce {
    pub fn new() -> Self {
        Self {
            state: random(),
            verifier: random(),
        }
    }
}

pub(crate) fn authorize_url(provider: &ProviderConfigData, pkce: &Pkce) -> Result<String> {
    let client = oauth_config::client(provider.kind)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(pkce.verifier.as_bytes()));
    let mut url = Url::parse(client.authorize).map_err(|_| SubscriptionError::Storage)?;
    url.query_pairs_mut()
        .extend_pairs(client.extra_authorize.iter().copied())
        .extend_pairs([
            ("response_type", "code"),
            ("client_id", oauth_config::client_id(provider)?),
            ("redirect_uri", oauth_config::redirect_uri(provider)?),
            ("scope", client.scopes),
            ("state", &pkce.state),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
    Ok(url.into())
}
