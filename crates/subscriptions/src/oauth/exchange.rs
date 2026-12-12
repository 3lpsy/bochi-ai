use crate::{
    catalog::Result,
    oauth_config::{self, TokenEncoding},
    remote,
};
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_providers::ProviderConfigData;
use serde_json::Value;

/// Posts a token request in the encoding the provider's client expects.
pub(crate) async fn exchange(
    operation: Operation,
    provider: &ProviderConfigData,
    fields: &[(&str, &str)],
    upstream: &reqwest::Client,
) -> Result<Value> {
    let client = oauth_config::client(provider.kind)?;
    let builder = upstream.post(client.token);
    // The built-in secret belongs to the built-in client only.
    let secret = client
        .client_secret
        .filter(|_| provider.oauth_client_id.is_none())
        .map(|secret| ("client_secret", secret));
    let fields = fields.iter().copied().chain(secret);
    let request = match client.token_encoding {
        TokenEncoding::JsonWithState => {
            builder.json(&fields.collect::<std::collections::BTreeMap<_, _>>())
        }
        TokenEncoding::Form => {
            let encoded = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(fields)
                .finish();
            builder
                .header("content-type", "application/x-www-form-urlencoded")
                .body(encoded)
        }
    };
    Unit::new(operation)
        .with_destination(provider.kind.name())
        .run_result(remote::oauth_json(request))
        .await
}

/// Trades an authorization code for tokens. The raw body also carries the signed-in identity.
pub(crate) async fn authorization_code(
    provider: &ProviderConfigData,
    code: &str,
    verifier: &str,
    state: &str,
    upstream: &reqwest::Client,
) -> Result<Value> {
    let fields = code_fields(provider, code, verifier, state)?;
    exchange(Operation::OauthExchange, provider, &fields, upstream).await
}

// The redirect must be the one the authorize address named, or the provider refuses the code.
pub(super) fn code_fields<'a>(
    provider: &'a ProviderConfigData,
    code: &'a str,
    verifier: &'a str,
    state: &'a str,
) -> Result<Vec<(&'static str, &'a str)>> {
    let client = oauth_config::client(provider.kind)?;
    let mut fields = vec![
        ("grant_type", "authorization_code"),
        ("client_id", oauth_config::client_id(provider)?),
        ("code", code),
        ("code_verifier", verifier),
        ("redirect_uri", oauth_config::redirect_uri(provider)?),
    ];
    if client.token_encoding == TokenEncoding::JsonWithState {
        fields.push(("state", state));
    }
    Ok(fields)
}
