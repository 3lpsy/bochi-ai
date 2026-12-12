use axum::{
    Json,
    extract::{FromRef, FromRequestParts},
    http::{HeaderMap, StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use bochi_ai_access::{Access, KeyAccess};

pub struct ModelCaller {
    pub key: KeyAccess,
    pub headers: HeaderMap,
}

impl<S: Send + Sync> FromRequestParts<S> for ModelCaller
where
    Access: FromRef<S>,
{
    type Rejection = Response;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let headers = normalize(parts.headers.clone()).map_err(|msg| {
            (
                StatusCode::BAD_REQUEST,
                Json(
                    serde_json::json!({"error":{"message":msg,"type":"gateway_error","code":400}}),
                ),
            )
                .into_response()
        })?;
        let key = Access::from_ref(state)
            .authorize_key(&headers, None)
            .await
            .map_err(IntoResponse::into_response)?;
        Ok(Self { key, headers })
    }
}

fn normalize(mut headers: HeaderMap) -> Result<HeaderMap, &'static str> {
    if !headers.contains_key("authorization") {
        for name in ["x-api-key", "x-goog-api-key"] {
            if let Some(key) = headers.get(name).and_then(|v| v.to_str().ok()) {
                let value = format!("Bearer {key}")
                    .parse()
                    .map_err(|_| "invalid authorization")?;
                headers.insert("authorization", value);
                break;
            }
        }
    }
    Ok(headers)
}

pub fn session_id(headers: &HeaderMap) -> Option<String> {
    let id = headers.get("x-bochi-session")?.to_str().ok()?;
    (bochi_ai_wire_meta::is_valid_id(id)
        && !["sk-", "vk-", "ghp_", "github_pat_"]
            .iter()
            .any(|prefix| id.starts_with(prefix)))
    .then(|| id.to_owned())
}
