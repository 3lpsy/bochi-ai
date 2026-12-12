use crate::{
    login_guard::{self, DiscoveryKey},
    session,
};
use axum::{
    Extension,
    extract::{ConnectInfo, Query, State},
    http::{
        HeaderMap, HeaderValue,
        header::{CACHE_CONTROL, SET_COOKIE},
    },
    response::{IntoResponse, Redirect, Response},
};
use bochi_ai_access::{
    Access, AccessError, SESSION_COOKIE, cookie_value, credential_digest as digest,
    decode_record as decode, generate_secret as secret,
};
use bochi_ai_oidc::{GroupClaim, Provider};
use bochi_ai_wire_session::{LoginParams, OidcIssuerConfigData, is_return_path};
use chrono::Utc;
use sea_orm::TransactionTrait;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

const BINDING: &str = "__Host-bochi-login";

#[derive(Serialize, Deserialize)]
struct Pending {
    binding: String,
    verifier: String,
    config_version: i64,
    expires: i64,
    /// The console path to open after sign-in, checked by `is_return_path` at login.
    #[serde(default)]
    next: Option<String>,
}
#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: String,
    iss: Option<String>,
}
async fn provider(a: &Access, cfg: &OidcIssuerConfigData) -> Result<Provider, AccessError> {
    let redirect = format!("{}/api/auth/callback", a.origin());
    let key = DiscoveryKey {
        issuer: cfg.issuer.clone(),
        client_id: cfg.client_id.clone(),
        redirect: redirect.clone(),
        ca_pem: cfg.ca_pem.clone(),
    };
    if let Some(cached) = login_guard::cached_provider(&key) {
        return Ok(cached);
    }
    let discovered = Provider::discover(
        &cfg.issuer,
        &cfg.client_id,
        &redirect,
        cfg.ca_pem.as_deref(),
    )
    .await
    .map_err(|_| AccessError::Provider)?;
    login_guard::store_provider(key, discovered.clone());
    Ok(discovered)
}
pub async fn login(
    State(a): State<Access>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Query(params): Query<LoginParams>,
) -> Result<Response, AccessError> {
    if !login_guard::is_login_allowed(peer.map(|Extension(ConnectInfo(addr))| addr), &headers) {
        return Err(AccessError::RateLimited);
    }
    if params
        .next
        .as_deref()
        .is_some_and(|next| !is_return_path(next))
    {
        return Err(AccessError::Invalid("return path"));
    }
    let (version, cfg) = a
        .issuer_settings(a.store().db())
        .await?
        .ok_or(AccessError::Missing)?;
    if !cfg.enabled {
        return Err(AccessError::Forbidden);
    }
    let provider = provider(&a, &cfg).await?;
    let state = secret()?;
    let binding = secret()?;
    let verifier = secret()?;
    let redirect = provider.authorize(&state, &verifier, &cfg.scopes);
    let pending = Pending {
        binding: digest(&binding),
        verifier: a.store().seal(&state, verifier.as_bytes())?,
        config_version: version,
        expires: Utc::now().timestamp() + 300,
        next: params.next,
    };
    crate::pending::save(&a, &digest(&state), serde_json::json!(pending)).await?;
    let response = Redirect::to(redirect.as_str());
    Ok((
        [
            (SET_COOKIE, session::cookie(BINDING, &binding, 300)),
            (CACHE_CONTROL, "no-store".into()),
        ],
        response,
    )
        .into_response())
}
pub async fn callback(
    State(a): State<Access>,
    h: HeaderMap,
    Query(q): Query<Callback>,
) -> Result<Response, AccessError> {
    let binding = cookie_value(&h, BINDING).ok_or(AccessError::Unauthorized)?;
    let code = q
        .code
        .as_deref()
        .filter(|s| !s.is_empty() && s.len() <= 8192)
        .ok_or(AccessError::Unauthorized)?;
    if q.state.len() != 43 {
        return Err(AccessError::Unauthorized);
    }
    let hash = digest(&q.state);
    let row = a
        .store()
        .get("oidc_pending", &hash)
        .await?
        .ok_or(AccessError::Unauthorized)?;
    let pending: Pending = decode(row.data)?;
    if pending.binding != digest(binding) || pending.expires <= Utc::now().timestamp() {
        return Err(AccessError::Unauthorized);
    }
    a.store().delete("oidc_pending", &hash, row.version).await?;
    // The credential and issuer must come from the same saved configuration.
    let tx = a.store().db().begin().await?;
    let (version, cfg) = a.issuer_settings(&tx).await?.ok_or(AccessError::Missing)?;
    if !cfg.enabled
        || version != pending.config_version
        || q.iss.as_ref().is_some_and(|iss| iss != &cfg.issuer)
    {
        return Err(AccessError::Unauthorized);
    }
    let encrypted = a
        .store()
        .get_in(&tx, "identity_secret", "default")
        .await?
        .ok_or(AccessError::Provider)?;
    let client = String::from_utf8(a.store().open(
        "console-oidc",
        encrypted.data.as_str().ok_or(AccessError::Storage)?,
    )?)
    .map_err(|_| AccessError::Storage)?;
    tx.commit().await?;
    let verifier = String::from_utf8(a.store().open(&q.state, &pending.verifier)?)
        .map_err(|_| AccessError::Storage)?;
    let provider = provider(&a, &cfg).await?;
    let groups = GroupClaim::new(&cfg.groups_claim, cfg.zitadel_organization_id.as_deref())
        .map_err(|_| AccessError::Provider)?;
    let identity = provider
        .identity(code, &verifier, &client, groups)
        .await
        .map_err(|_| AccessError::Provider)?;
    let token = a.oidc_session(identity, version).await?;
    let cookie = session::cookie(SESSION_COOKIE, &token.value, token.max_age);
    // Checked again so a stored row can never send the browser to another origin.
    let next = pending
        .next
        .as_deref()
        .filter(|next| is_return_path(next))
        .unwrap_or("/");
    let mut response = Redirect::to(next).into_response();
    response.headers_mut().append(
        SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| AccessError::Storage)?,
    );
    response.headers_mut().append(
        SET_COOKIE,
        HeaderValue::from_str(&session::cookie(BINDING, "", 0))
            .map_err(|_| AccessError::Storage)?,
    );
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
