use crate::mutation::KeyMutation;
use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_access::{
    Access, AccessError, credential_digest, decode_record as decode,
    key_management::{self, KeyRevision, Provisioning},
    key_ops::resolve,
    key_status,
};
use bochi_ai_wire_keys::{
    VirtualKeyData, VirtualKeyDetailsData, VirtualKeyInfoData, VirtualKeyIssuedData,
};
use bochi_ai_wire_keys::{
    VirtualKeyDeleteData, VirtualKeyDeleteResultData, VirtualKeyInfoParams, VirtualKeyReferenceData,
};
use serde_json::json;

pub async fn generate(
    State(a): State<Access>,
    Json(input): Json<KeyMutation>,
) -> Result<Json<VirtualKeyIssuedData>, AccessError> {
    let input = input.generate()?;
    let (row, secret) =
        key_management::issue(&a, Provisioning::Compatibility, input.fields, input.key).await?;
    Ok(Json(legacy_issued(row, secret)))
}
fn legacy_issued(row: KeyRevision, secret: String) -> VirtualKeyIssuedData {
    let hash = credential_digest(&secret);
    VirtualKeyIssuedData {
        key_data: row.key,
        key: secret,
        token: hash.clone(),
        key_hash: hash,
    }
}
pub async fn update(
    State(a): State<Access>,
    Json(mut input): Json<KeyMutation>,
) -> Result<Json<VirtualKeyData>, AccessError> {
    let reference = input.key.take().ok_or(AccessError::Invalid("key"))?;
    let row = key_management::change(&a, Provisioning::Compatibility, &reference, None, || {
        input.fields()
    })
    .await?;
    Ok(Json(row.key))
}

pub async fn block(
    State(access): State<Access>,
    Json(input): Json<VirtualKeyReferenceData>,
) -> Result<Json<VirtualKeyData>, AccessError> {
    set_blocked(access, input.key, true).await
}
pub async fn unblock(
    State(access): State<Access>,
    Json(input): Json<VirtualKeyReferenceData>,
) -> Result<Json<VirtualKeyData>, AccessError> {
    set_blocked(access, input.key, false).await
}
async fn set_blocked(
    a: Access,
    reference: String,
    blocked: bool,
) -> Result<Json<VirtualKeyData>, AccessError> {
    let tx = a.store().begin_write().await?;
    let id = resolve(&a, &tx, &reference).await?;
    let row = a
        .store()
        .get_in(&tx, "keys", &id)
        .await?
        .ok_or(AccessError::Missing)?;
    let mut key: VirtualKeyData = decode(row.data)?;
    if key.revoked {
        return Err(AccessError::Conflict);
    }
    key.blocked = blocked;
    a.store()
        .put_in(&tx, "keys", &id, json!(key), Some(row.version))
        .await?;
    tx.commit().await?;
    Ok(Json(key))
}
pub async fn rotate(
    State(a): State<Access>,
    Json(q): Json<VirtualKeyReferenceData>,
) -> Result<Json<VirtualKeyIssuedData>, AccessError> {
    let (row, secret) = key_management::rotate(&a, &q.key, None).await?;
    Ok(Json(legacy_issued(row, secret)))
}

pub async fn delete(
    State(a): State<Access>,
    Json(q): Json<VirtualKeyDeleteData>,
) -> Result<Json<VirtualKeyDeleteResultData>, AccessError> {
    if q.keys.is_empty() || q.keys.len() > 100 {
        return Err(AccessError::Invalid("keys"));
    }
    let tx = a.store().begin_write().await?;
    let mut deleted = vec![];
    for value in q.keys {
        deleted.push(
            key_management::revoke_in(&a, &tx, &value, None)
                .await?
                .key
                .id,
        );
    }
    tx.commit().await?;
    Ok(Json(VirtualKeyDeleteResultData {
        deleted_keys: deleted,
    }))
}
pub async fn info(
    State(a): State<Access>,
    headers: axum::http::HeaderMap,
    Query(q): Query<VirtualKeyInfoParams>,
) -> Result<Json<VirtualKeyInfoData>, AccessError> {
    let scope = bochi_ai_access::ReadScope::read(&a, &headers).await?;
    let row = scope
        .key(&a, q.key.as_deref())
        .await?
        .ok_or(AccessError::Invalid("key"))?;
    let key = decode(row.data)?;
    let hash = a
        .store()
        .get("key_binding", &row.id)
        .await?
        .map(|record| decode::<String>(record.data))
        .transpose()?;
    let status = key_status(&key).to_owned();
    let spend = a.ledger().spent("key", &row.id).await? as f64 / 1_000_000.0;
    Ok(Json(VirtualKeyInfoData {
        key: hash.clone(),
        info: VirtualKeyDetailsData {
            key_data: key,
            status,
            spend,
            token: hash.clone(),
            key_hash: hash,
        },
    }))
}
