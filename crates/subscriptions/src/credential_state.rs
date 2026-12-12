use crate::{SubscriptionError, catalog::Result};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{CredentialStateData, RecordData};
use sea_orm::DatabaseTransaction;
use sha2::{Digest, Sha256};

pub(super) fn metadata(
    owner: &RecordData,
    provider: &RecordData,
    configured: bool,
    enrollment: &str,
) -> CredentialStateData {
    let state = format!(
        "{}/{}/{}/{}/{configured}/{enrollment}",
        owner.incarnation, owner.version, provider.incarnation, provider.version
    );
    CredentialStateData {
        configured,
        generation: format!("{:x}", Sha256::digest(state.as_bytes())),
    }
}

pub(super) fn ensure_generation(state: &CredentialStateData, expected: &str) -> Result<()> {
    if state.generation != expected {
        return Err(SubscriptionError::Conflict);
    }
    Ok(())
}

// Keep the deletion revision so an older observation of an empty slot cannot enroll again.
pub(super) async fn clear(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    resource: &str,
    owner: &RecordData,
    kind: &str,
    old: Option<&RecordData>,
) -> Result<()> {
    if old.is_none_or(|row| !row.data.is_null()) {
        let cleared = store
            .put_in(
                tx,
                kind,
                &owner.incarnation,
                serde_json::Value::Null,
                old.map(|row| row.version),
            )
            .await?;
        bochi_ai_admin_audit::record_change(
            tx,
            resource,
            &owner.id,
            "credential_removed",
            cleared.version,
        )
        .await
        .map_err(|_| SubscriptionError::Storage)?;
    }
    Ok(())
}
