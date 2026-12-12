use axum::{
    Json,
    extract::State,
    http::{
        HeaderMap, StatusCode,
        header::{CACHE_CONTROL, SET_COOKIE},
    },
    response::{IntoResponse, Response},
};
use bochi_ai_access::{Access, AccessError, SESSION_COOKIE, resolve_principal};

pub(crate) fn cookie(name: &str, value: &str, max_age: u64) -> String {
    format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={max_age}")
}
pub async fn session(State(a): State<Access>, headers: HeaderMap) -> Result<Response, AccessError> {
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(resolve_principal(&a, &headers, false).await?),
    )
        .into_response())
}
pub async fn bootstrap(
    State(a): State<Access>,
    headers: HeaderMap,
) -> Result<Response, AccessError> {
    let (principal, token) = a.bootstrap_session(&headers).await?;
    Ok((
        [
            (
                SET_COOKIE,
                cookie(SESSION_COOKIE, &token.value, token.max_age),
            ),
            (CACHE_CONTROL, "no-store".into()),
        ],
        Json(principal),
    )
        .into_response())
}
pub async fn logout(State(a): State<Access>, headers: HeaderMap) -> Result<Response, AccessError> {
    a.revoke_session(&headers).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(SET_COOKIE, cookie(SESSION_COOKIE, "", 0))],
    )
        .into_response())
}
pub async fn status(State(a): State<Access>) -> Result<Response, AccessError> {
    Ok(([(CACHE_CONTROL, "no-store")], Json(a.auth_status().await?)).into_response())
}
