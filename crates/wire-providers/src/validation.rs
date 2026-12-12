use crate::{ProviderAuth, ProviderConfigData, ProviderKind};
use url::Url;
use validator::ValidationError;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ProviderUrlError(pub &'static str);

pub fn validated_base_url(provider: &ProviderConfigData) -> Result<&str, ProviderUrlError> {
    let canonical = match provider.kind {
        ProviderKind::Codex => Some("https://chatgpt.com/backend-api/codex"),
        ProviderKind::Claude => Some("https://api.anthropic.com/v1"),
        ProviderKind::Antigravity => Some("https://daily-cloudcode-pa.googleapis.com"),
        ProviderKind::Compatible => None,
    };
    let value = provider
        .base_url
        .as_deref()
        .map(|v| v.trim_end_matches('/'))
        .or(canonical)
        .ok_or(ProviderUrlError("missing provider base URL"))?;
    let url = Url::parse(value).map_err(|_| ProviderUrlError("invalid provider base URL"))?;
    if url.scheme() != "https"
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || canonical.is_some_and(|fixed| value != fixed)
    {
        return Err(ProviderUrlError(
            "use a verified HTTPS provider endpoint without credentials or query",
        ));
    }
    Ok(value)
}
pub(crate) fn validate_configuration(p: &ProviderConfigData) -> Result<(), ValidationError> {
    validated_base_url(p).map_err(|_| ValidationError::new("endpoint"))?;
    if let Some(redirect) = &p.redirect_uri {
        let valid = Url::parse(redirect).is_ok_and(|u| {
            u.has_host()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
                && (u.scheme() == "https"
                    || (u.scheme() == "http"
                        && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
        });
        if !valid {
            return Err(ValidationError::new("redirect"));
        }
    }
    if p.kind != ProviderKind::Compatible && (p.metered || p.auth != ProviderAuth::None) {
        return Err(ValidationError::new("subscription_auth"));
    }
    Ok(())
}
