use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use bochi_ai_access::{
    Access, AccessError, decode_record,
    key_management::{self, Provisioning, validate_key_id},
};
use bochi_ai_wire_keys::{
    VirtualKeyFields,
    native::{
        VirtualKeyData, VirtualKeyEditFields, VirtualKeyInfoData, VirtualKeyIssuedData,
        VirtualKeyRevisionData, VirtualKeyRotateData, VirtualKeyStoreData, VirtualKeyUpdateData,
    },
};
use bochi_ai_wire_meta::RecordDeleteParams;

pub(crate) fn fields(edit: VirtualKeyEditFields) -> Result<VirtualKeyFields, AccessError> {
    let options = edit.options;
    let budget = options.max_budget_micros;
    if budget
        .flatten()
        .is_some_and(|v| !(0..=1_000_000_000_000_000).contains(&v))
    {
        return Err(AccessError::Invalid("budget amount"));
    }
    Ok(VirtualKeyFields {
        key_alias: options.key_alias,
        team_id: edit.team_id,
        models: edit.models,
        max_budget: budget.map(|v| v.map(|micros| micros as f64 / 1_000_000.0)),
        user_id: options.user_id,
        blocked: options.blocked,
        budget_id: options.budget_id,
        duration: None,
        expires: options.expires_at,
    })
}
pub async fn issue(
    State(access): State<Access>,
    Json(input): Json<VirtualKeyStoreData>,
) -> Result<(StatusCode, Json<VirtualKeyIssuedData>), AccessError> {
    let (row, secret) =
        key_management::issue(&access, Provisioning::Existing, fields(input.into())?, None).await?;
    Ok((
        StatusCode::CREATED,
        Json(VirtualKeyIssuedData {
            key_id: row.key.id,
            version: row.version,
            secret,
        }),
    ))
}
pub async fn read(
    State(access): State<Access>,
    Path(id): Path<String>,
) -> Result<Json<VirtualKeyInfoData>, AccessError> {
    let (row, credential_fingerprint) = bochi_ai_access::managed_keys::read(&access, &id).await?;
    let data = VirtualKeyData::from(decode_record::<bochi_ai_wire_keys::VirtualKeyData>(
        row.data,
    )?);
    let spend_micros = access.ledger().spent("key", &id).await?;
    Ok(Json(VirtualKeyInfoData {
        credential_fingerprint,
        version: row.version,
        data,
        spend_micros,
    }))
}
pub async fn update(
    State(access): State<Access>,
    Path(id): Path<String>,
    Json(input): Json<VirtualKeyUpdateData>,
) -> Result<Json<VirtualKeyRevisionData>, AccessError> {
    validate_key_id(&id)?;
    let row = key_management::change(
        &access,
        Provisioning::Existing,
        &id,
        Some(input.version),
        || fields(input.data),
    )
    .await?;
    Ok(Json(VirtualKeyRevisionData {
        key_id: id,
        version: row.version,
    }))
}
pub async fn rotate(
    State(access): State<Access>,
    Path(id): Path<String>,
    Json(input): Json<VirtualKeyRotateData>,
) -> Result<Json<VirtualKeyIssuedData>, AccessError> {
    validate_key_id(&id)?;
    let (row, secret) = key_management::rotate(&access, &id, Some(input.version)).await?;
    Ok(Json(VirtualKeyIssuedData {
        key_id: id,
        version: row.version,
        secret,
    }))
}
pub async fn revoke(
    State(access): State<Access>,
    Path(id): Path<String>,
    Query(q): Query<RecordDeleteParams>,
) -> Result<Json<VirtualKeyRevisionData>, AccessError> {
    validate_key_id(&id)?;
    let tx = access.store().begin_write().await?;
    let row = key_management::revoke_in(&access, &tx, &id, Some(q.version)).await?;
    tx.commit().await?;
    Ok(Json(VirtualKeyRevisionData {
        key_id: id,
        version: row.version,
    }))
}
