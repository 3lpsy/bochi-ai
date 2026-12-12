use crate::SubscriptionError::Invalid;
use crate::catalog::{Kind, Result, is_id, now};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_wire_providers::is_provider_token;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Tokens {
    pub generation: String,
    pub access: String,
    pub refresh: Option<String>,
    pub expires_at: Option<i64>,
    pub account_id: Option<String>,
}
pub(crate) fn claims(raw: &str) -> Option<Value> {
    let mut parts = raw.split('.');
    let _header = parts.next()?;
    let body = parts.next()?;
    parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body).ok()?).ok()
}
pub(crate) fn seconds(v: &Value) -> Option<i64> {
    let time = v.as_i64().or_else(|| v.as_str()?.parse::<i64>().ok());
    time.map(|n| if n > 10_000_000_000 { n / 1000 } else { n })
        .filter(|n| *n > 0)
        .or_else(|| {
            chrono::DateTime::parse_from_rfc3339(v.as_str()?)
                .ok()
                .map(|d| d.timestamp())
        })
}
pub(crate) fn parse(kind: Kind, v: &Value) -> Result<Tokens> {
    if (v.get("claudeAiOauth").is_some() && kind != Kind::Claude)
        || (v.get("tokens").is_some() && kind != Kind::Codex)
        || v.get("type")
            .and_then(Value::as_str)
            .is_some_and(|s| s != kind.name())
    {
        return Err(Invalid("file is for another provider"));
    }
    let source = v
        .get("claudeAiOauth")
        .or_else(|| v.get("tokens"))
        .unwrap_or(v);
    let access = source
        .get("access_token")
        .or_else(|| source.get("accessToken"))
        .and_then(Value::as_str)
        .filter(|s| is_provider_token(s))
        .ok_or(Invalid("credential needs a valid access token"))?;
    let refresh = source
        .get("refresh_token")
        .or_else(|| source.get("refreshToken"))
        .filter(|v| !v.is_null())
        .map(|value| {
            value
                .as_str()
                .filter(|s| is_provider_token(s))
                .ok_or(Invalid("invalid refresh token"))
        })
        .transpose()?
        .map(str::to_owned);
    // Claims supply scheduling and upstream routing hints only; the provider authenticates the token.
    let access_claims = claims(access);
    let id_claims = source
        .get("id_token")
        .and_then(Value::as_str)
        .and_then(claims);
    let nested_id = |doc: &Value| {
        doc.pointer("/https:~1~1api.openai.com~1auth/chatgpt_account_id")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let account_id = source
        .get("account_id")
        // An Antigravity credential belongs to a Cloud project, which every request names.
        .or_else(|| {
            source
                .get("project_id")
                .filter(|_| kind == Kind::Antigravity)
        })
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| id_claims.as_ref().and_then(nested_id))
        .or_else(|| access_claims.as_ref().and_then(nested_id));
    if account_id.as_deref().is_some_and(|id| !is_id(id)) {
        return Err(Invalid("invalid upstream account identifier"));
    }
    let explicit = source
        .get("expires_at")
        .or_else(|| source.get("expiresAt"))
        .or_else(|| source.get("expired"))
        .filter(|v| !v.is_null());
    let expires_at = match explicit {
        Some(value) => Some(seconds(value).ok_or(Invalid("invalid credential expiry"))?),
        None => source
            .get("expires_in")
            .and_then(Value::as_i64)
            .filter(|n| (0..=315_360_000).contains(n))
            .map(|n| now() + n)
            .or_else(|| access_claims.as_ref()?.get("exp").and_then(seconds)),
    };
    Ok(Tokens {
        generation: uuid::Uuid::new_v4().to_string(),
        access: access.to_owned(),
        refresh,
        expires_at,
        account_id,
    })
}
