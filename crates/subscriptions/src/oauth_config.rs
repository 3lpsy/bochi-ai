use crate::{SubscriptionError::Invalid, catalog::Result};
use bochi_ai_provider_catalog::{OAuthClient, oauth_client};
use bochi_ai_wire_providers::{ProviderConfigData, ProviderKind};

pub(crate) use bochi_ai_provider_catalog::TokenEncoding;

pub(crate) fn client(kind: ProviderKind) -> Result<&'static OAuthClient> {
    oauth_client(kind).ok_or(Invalid("this provider uses a managed API credential"))
}

/// The provider record may override the built-in client, for an operator-registered one.
pub(crate) fn client_id(provider: &ProviderConfigData) -> Result<&str> {
    match &provider.oauth_client_id {
        Some(id) => Ok(id),
        None => Ok(client(provider.kind)?.client_id),
    }
}

pub(crate) fn redirect_uri(provider: &ProviderConfigData) -> Result<&str> {
    match &provider.redirect_uri {
        Some(uri) => Ok(uri),
        None => Ok(client(provider.kind)?.redirect_uri),
    }
}
