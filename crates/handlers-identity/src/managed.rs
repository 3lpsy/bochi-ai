use axum::{
    Json,
    extract::{Query, State, rejection::JsonRejection},
    http::StatusCode,
};
use bochi_ai_access::{Access, AccessError, decode_record};
use bochi_ai_wire_meta::RecordDeleteParams;
use bochi_ai_wire_session::{OidcIssuerConfigUpdateData, OidcIssuerStateData, OidcIssuerStoreData};
use sea_orm::TransactionTrait;
use validator::Validate;

pub async fn get(State(access): State<Access>) -> Result<Json<OidcIssuerStateData>, AccessError> {
    let tx = access.store().db().begin().await?;
    let issuer = access
        .store()
        .get_in(&tx, "oidc", "default")
        .await?
        .ok_or(AccessError::Missing)?;
    let client_secret_configured = access
        .store()
        .get_in(&tx, "identity_secret", "default")
        .await?
        .is_some();
    tx.commit().await?;
    Ok(Json(OidcIssuerStateData {
        incarnation: issuer.incarnation,
        version: issuer.version,
        config: decode_record(issuer.data)?,
        client_secret_configured,
    }))
}

pub async fn put(
    State(access): State<Access>,
    body: Result<Json<OidcIssuerStoreData>, JsonRejection>,
) -> Result<Json<OidcIssuerStateData>, AccessError> {
    let Json(input) = body.map_err(|_| AccessError::Invalid("OIDC configuration body"))?;
    input
        .validate()
        .map_err(|_| AccessError::Invalid("version or client secret"))?;
    let update = OidcIssuerConfigUpdateData {
        config: input.config,
        client_secret: input.client_secret,
    };
    super::config::save(&access, update, Some(input.version))
        .await
        .map(Json)
}

pub async fn remove(
    State(access): State<Access>,
    Query(params): Query<RecordDeleteParams>,
) -> Result<StatusCode, AccessError> {
    if params.version < 1 {
        return Err(AccessError::Invalid("version"));
    }
    let store = access.store();
    let tx = store.begin_write().await?;
    if store.get_in(&tx, "oidc", "default").await?.is_none() {
        return Err(AccessError::Missing);
    }
    store
        .delete_in(&tx, "oidc", "default", params.version)
        .await?;
    if let Some(secret) = store.get_in(&tx, "identity_secret", "default").await? {
        store
            .delete_in(&tx, "identity_secret", "default", secret.version)
            .await?;
    }
    tx.commit().await?;
    crate::login_guard::invalidate_discovery_cache();
    Ok(StatusCode::NO_CONTENT)
}
