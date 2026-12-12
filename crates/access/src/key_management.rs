use crate::{
    Access, AccessError, decode_record, generate_secret,
    key_ops::{apply, mint, resolve},
    validate_id,
};
use bochi_ai_wire_keys::{VirtualKeyData, VirtualKeyFields};
use sea_orm::DatabaseTransaction;
use serde_json::json;

pub struct KeyRevision {
    pub key: VirtualKeyData,
    pub version: i64,
}

pub fn validate_key_id(id: &str) -> Result<(), AccessError> {
    if !id.starts_with("vk-") {
        return Err(AccessError::Invalid("key identifier"));
    }
    validate_id(id)
}

pub enum Provisioning {
    Existing,
    Compatibility,
}

impl Provisioning {
    pub(crate) async fn ensure_scope(
        &self,
        access: &Access,
        tx: &DatabaseTransaction,
        key: &VirtualKeyData,
    ) -> Result<(), AccessError> {
        if matches!(self, Self::Compatibility) {
            return crate::key_ops::ensure_owner(access, tx, key).await;
        }
        let team = access
            .store()
            .get_in(tx, "teams", &key.team_id)
            .await?
            .ok_or(AccessError::Invalid("team"))?;
        let team: crate::team::Team = decode_record(team.data)?;
        if team.blocked {
            return Err(AccessError::Forbidden);
        }
        access.ensure_owner(tx, key).await?;
        for grant in &key.models {
            if grant == "all-team-models"
                || (grant != "*" && !team.models.iter().any(|m| m == "*" || m == grant))
            {
                return Err(AccessError::Invalid("team model grant"));
            }
        }
        for id in [team.budget_id.as_ref(), key.budget_id.as_ref()]
            .into_iter()
            .flatten()
        {
            let row = access
                .store()
                .get_in(tx, "budgets", id)
                .await?
                .ok_or(AccessError::Invalid("budget"))?;
            let budget: crate::budget::Budget = decode_record(row.data)?;
            if budget.archived {
                return Err(AccessError::Invalid("archived budget"));
            }
        }
        Ok(())
    }
}

pub(crate) fn initial(
    provisioning: &Provisioning,
    id: String,
    fields: VirtualKeyFields,
) -> Result<VirtualKeyData, AccessError> {
    let (team_id, models) = match provisioning {
        Provisioning::Existing => (String::new(), Vec::new()),
        Provisioning::Compatibility => ("default".into(), vec!["*".into()]),
    };
    let mut key = VirtualKeyData {
        id: id.clone(),
        key_alias: id,
        team_id,
        user_id: None,
        models,
        max_budget: None,
        budget_id: None,
        expires: None,
        created_at: Some(chrono::Utc::now()),
        blocked: false,
        revoked: false,
        secret_hint: None,
    };
    apply(&mut key, fields)?;
    Ok(key)
}

pub async fn issue(
    access: &Access,
    provisioning: Provisioning,
    fields: VirtualKeyFields,
    supplied: Option<String>,
) -> Result<(KeyRevision, String), AccessError> {
    let id = format!("vk-{}", generate_secret()?);
    let mut key = initial(&provisioning, id, fields)?;
    let tx = access.store().begin_write().await?;
    provisioning.ensure_scope(access, &tx, &key).await?;
    let secret = mint(access, &tx, &mut key, supplied).await?;
    let version = access
        .store()
        .put_in(&tx, "keys", &key.id, json!(&key), None)
        .await?
        .version;
    tx.commit().await?;
    Ok((KeyRevision { key, version }, secret))
}
async fn load(
    access: &Access,
    tx: &DatabaseTransaction,
    reference: &str,
    expected: Option<i64>,
) -> Result<KeyRevision, AccessError> {
    let id = resolve(access, tx, reference).await?;
    let row = access
        .store()
        .get_in(tx, "keys", &id)
        .await?
        .ok_or(AccessError::Missing)?;
    if expected.is_some_and(|v| v != row.version) {
        return Err(AccessError::Conflict);
    }
    Ok(KeyRevision {
        key: decode_record(row.data)?,
        version: row.version,
    })
}
async fn save(
    access: &Access,
    tx: &DatabaseTransaction,
    mut row: KeyRevision,
) -> Result<KeyRevision, AccessError> {
    row.version = access
        .store()
        .put_in(tx, "keys", &row.key.id, json!(&row.key), Some(row.version))
        .await?
        .version;
    Ok(row)
}

pub async fn change(
    access: &Access,
    provisioning: Provisioning,
    id: &str,
    expected: Option<i64>,
    fields: impl FnOnce() -> Result<VirtualKeyFields, AccessError>,
) -> Result<KeyRevision, AccessError> {
    let tx = access.store().begin_write().await?;
    let mut row = load(access, &tx, id, expected).await?;
    if row.key.revoked {
        return Err(AccessError::Conflict);
    }
    apply(&mut row.key, fields()?)?;
    provisioning.ensure_scope(access, &tx, &row.key).await?;
    let row = save(access, &tx, row).await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn rotate(
    access: &Access,
    id: &str,
    expected: Option<i64>,
) -> Result<(KeyRevision, String), AccessError> {
    let tx = access.store().begin_write().await?;
    let mut row = load(access, &tx, id, expected).await?;
    if row.key.revoked {
        return Err(AccessError::Conflict);
    }
    let secret = mint(access, &tx, &mut row.key, None).await?;
    // Rotating through either API invalidates a previously observed edit revision.
    let row = save(access, &tx, row).await?;
    tx.commit().await?;
    Ok((row, secret))
}
pub async fn revoke_in(
    access: &Access,
    tx: &DatabaseTransaction,
    id: &str,
    expected: Option<i64>,
) -> Result<KeyRevision, AccessError> {
    let mut row = load(access, tx, id, expected).await?;
    row.key.revoked = true;
    save(access, tx, row).await
}
