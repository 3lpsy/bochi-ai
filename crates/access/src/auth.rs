use crate::{
    Access, AccessError,
    account::bearer,
    session::{Session, load_session},
};
use axum::http::{HeaderMap, header::COOKIE};
use bochi_ai_trace_context::{Operation, note_actor, operation_result};
use bochi_ai_wire_session::{ConsoleRole, ConsoleSessionData};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut matching = headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter(|(key, _)| *key == name);
    let (_, value) = matching.next()?;
    (matching.next().is_none() && !value.is_empty() && value.len() <= 512).then_some(value)
}
pub(crate) fn owns_request(a: &Access, headers: &HeaderMap) -> Result<(), AccessError> {
    let mut origins = headers.get_all("origin").iter();
    if headers.get("x-bochi-request").and_then(|h| h.to_str().ok()) != Some("1")
        || origins
            .next()
            .is_some_and(|h| h.as_bytes() != a.origin.as_bytes())
        || origins.next().is_some()
        || headers
            .get("sec-fetch-site")
            .is_some_and(|h| h != "same-origin" && h != "none")
    {
        return Err(AccessError::Forbidden);
    }
    Ok(())
}
pub(crate) fn bootstrap_key(a: &Access, h: &HeaderMap) -> Result<(), AccessError> {
    let hash = Sha256::digest(bearer(h)?.as_bytes());
    if !bool::from(a.bootstrap[..].ct_eq(&hash[..])) {
        return Err(AccessError::Unauthorized);
    }
    Ok(())
}
pub(crate) fn operator() -> ConsoleSessionData {
    ConsoleSessionData {
        user_id: "bootstrap".into(),
        role: ConsoleRole::GatewayAdmin,
        team_id: None,
        models: Default::default(),
    }
}
/// The console principal of a request: the bootstrap token or a signed-in session.
pub async fn principal(
    a: &Access,
    h: &HeaderMap,
    write: bool,
) -> Result<ConsoleSessionData, AccessError> {
    let principal = operation_result(Operation::AuthSession, resolve(a, h, write)).await?;
    note_actor(&principal.user_id);
    Ok(principal)
}

async fn resolve(
    a: &Access,
    h: &HeaderMap,
    write: bool,
) -> Result<ConsoleSessionData, AccessError> {
    if h.contains_key("authorization") {
        bootstrap_key(a, h)?;
        return Ok(operator());
    }
    if write {
        owns_request(a, h)?
    }
    let session: Session = load_session(a, h).await?;
    if session.bootstrap {
        return Ok(operator());
    }
    crate::mapping::grants(
        a,
        &session.user_id,
        &session.groups,
        session.provider_version,
        None,
    )
    .await
}
