use super::credential::{binding, fingerprint, validate_random};
use crate::{
    Access, AccessError, credential_digest,
    key_management::{Provisioning, initial, validate_key_id},
    key_ops::mint,
};
use bochi_ai_wire_keys::{
    VirtualKeyData, VirtualKeyFields, native::ManagedVirtualKeyCredentialData,
};
use bochi_ai_wire_meta::RecordData;
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;

#[derive(Serialize, Deserialize)]
struct Receipt {
    from_version: i64,
    committed_version: i64,
    previous_fingerprint: Option<String>,
}

fn response(id: &str, version: i64, hash: &str) -> ManagedVirtualKeyCredentialData {
    ManagedVirtualKeyCredentialData {
        key_id: id.to_owned(),
        version,
        credential_fingerprint: fingerprint(hash),
    }
}

pub async fn update(
    access: &Access,
    id: &str,
    version: i64,
    secret: String,
    previous_secret: Option<String>,
    fields: Option<VirtualKeyFields>,
) -> Result<(bool, ManagedVirtualKeyCredentialData), AccessError> {
    let proposed = prepare(id, version, &secret, previous_secret.as_deref(), fields)?;
    let hash = credential_digest(&secret);
    let previous = previous_secret.as_deref().map(credential_digest);
    let proof = previous.as_deref().map(fingerprint);
    let store = access.store();
    let tx = store.begin_write().await?;
    let old = store.get_in(&tx, "keys", id).await?;
    let created = old.is_none();
    let (mut key, marker) = match old.as_ref() {
        Some(row) => {
            let key: VirtualKeyData =
                serde_json::from_value(row.data.clone()).map_err(|_| AccessError::Storage)?;
            if key.revoked {
                return Err(AccessError::Conflict);
            }
            let marker = store
                .get_in(&tx, "managed_key_receipt", &row.incarnation)
                .await?;
            let active = binding(access, &tx, id)
                .await?
                .ok_or(AccessError::Conflict)?;
            if active == hash {
                ensure_replay(
                    marker.as_ref(),
                    version,
                    row.version,
                    proof.as_deref(),
                    proposed,
                    &key,
                )?;
                tx.commit().await?;
                return Ok((false, response(id, row.version, &hash)));
            }
            if version == 0 || version != row.version {
                return Err(AccessError::Conflict);
            }
            if let Some(previous) = &previous {
                if !bool::from(active.as_bytes().ct_eq(previous.as_bytes())) {
                    return Err(AccessError::Conflict);
                }
            } else if marker.is_none() {
                return Err(AccessError::Conflict);
            }
            (key, marker)
        }
        None => (proposed.ok_or(AccessError::Missing)?, None),
    };
    Provisioning::Existing
        .ensure_scope(access, &tx, &key)
        .await?;
    mint(access, &tx, &mut key, Some(secret)).await?;
    let row = store
        .put_in(
            &tx,
            "keys",
            id,
            json!(&key),
            old.as_ref().map(|r| r.version),
        )
        .await?;
    let receipt = Receipt {
        from_version: version,
        committed_version: row.version,
        previous_fingerprint: proof,
    };
    store
        .put_in(
            &tx,
            "managed_key_receipt",
            &row.incarnation,
            json!(receipt),
            marker.map(|r| r.version),
        )
        .await?;
    tx.commit().await?;
    Ok((created, response(id, row.version, &hash)))
}

fn ensure_replay(
    marker: Option<&RecordData>,
    from: i64,
    current: i64,
    proof: Option<&str>,
    proposed: Option<VirtualKeyData>,
    key: &VirtualKeyData,
) -> Result<(), AccessError> {
    let row = marker.ok_or(AccessError::Conflict)?;
    let receipt: Receipt =
        serde_json::from_value(row.data.clone()).map_err(|_| AccessError::Storage)?;
    if receipt.from_version != from
        || receipt.committed_version != current
        || receipt.previous_fingerprint.as_deref() != proof
    {
        return Err(AccessError::Conflict);
    }
    if let Some(mut proposed) = proposed {
        proposed.created_at = key.created_at;
        proposed.secret_hint.clone_from(&key.secret_hint);
        if proposed != *key {
            return Err(AccessError::Conflict);
        }
    }
    Ok(())
}

fn prepare(
    id: &str,
    version: i64,
    secret: &str,
    previous_secret: Option<&str>,
    fields: Option<VirtualKeyFields>,
) -> Result<Option<VirtualKeyData>, AccessError> {
    validate_key_id(id)?;
    validate_random(secret, "sk-")?;
    if id.strip_prefix("vk-") == secret.strip_prefix("sk-") {
        return Err(AccessError::Invalid("independent key ID and credential"));
    }
    if version < 0
        || (version == 0) != fields.is_some()
        || (version == 0 && previous_secret.is_some())
    {
        return Err(AccessError::Invalid("managed credential operation"));
    }
    if previous_secret
        .as_ref()
        .is_some_and(|s| !s.starts_with("sk-") || s.len() > 512)
    {
        return Err(AccessError::Invalid("previous credential"));
    }
    if version == 0 {
        validate_random(id, "vk-")?;
    }
    fields
        .map(|f| initial(&Provisioning::Existing, id.to_owned(), f))
        .transpose()
}
