use crate::{Access, AccessError, key_management::validate_key_id};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_wire_meta::RecordData;
use sea_orm::{ConnectionTrait, TransactionTrait};
use sha2::{Digest, Sha256};

pub(super) fn fingerprint(hash: &str) -> String {
    hex::encode(
        Sha256::new()
            .chain_update(b"bochi:virtual-key:v1:")
            .chain_update(hash)
            .finalize(),
    )
}

pub(super) fn validate_random(value: &str, prefix: &str) -> Result<(), AccessError> {
    let encoded = value
        .strip_prefix(prefix)
        .filter(|part| part.len() == 43)
        .ok_or(AccessError::Invalid("managed credential format"))?;
    let mut bytes = [0; 32];
    URL_SAFE_NO_PAD
        .decode_slice(encoded, &mut bytes)
        .map_err(|_| AccessError::Invalid("managed credential encoding"))?;
    if bytes == [0; 32] {
        return Err(AccessError::Invalid("empty managed credential"));
    }
    Ok(())
}

pub(super) async fn binding(
    access: &Access,
    tx: &impl ConnectionTrait,
    id: &str,
) -> Result<Option<String>, AccessError> {
    access
        .store()
        .get_in(tx, "key_binding", id)
        .await?
        .map(|row| serde_json::from_value(row.data).map_err(|_| AccessError::Storage))
        .transpose()
}

pub async fn read(access: &Access, id: &str) -> Result<(RecordData, Option<String>), AccessError> {
    validate_key_id(id)?;
    let tx = access.store().db().begin().await?;
    let row = access
        .store()
        .get_in(&tx, "keys", id)
        .await?
        .ok_or(AccessError::Missing)?;
    let fingerprint = binding(access, &tx, id)
        .await?
        .map(|hash| fingerprint(&hash));
    tx.commit().await?;
    Ok((row, fingerprint))
}
