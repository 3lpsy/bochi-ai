use crate::{
    Access, AccessError,
    account::{digest, secret},
    team::Team,
    validation,
};
use bochi_ai_wire_keys::VirtualKeyData;
use bochi_ai_wire_keys::VirtualKeyFields;
use bochi_ai_wire_meta::RecordData;
use chrono::{Duration, Utc};
use sea_orm::{DatabaseTransaction, TransactionTrait};
use serde_json::json;
pub fn expiry(duration: &str) -> Result<chrono::DateTime<Utc>, AccessError> {
    if duration.len() < 2 || duration.len() > 10 || !duration.is_ascii() {
        return Err(AccessError::Invalid("duration"));
    }
    let (n, unit) = duration.split_at(duration.len() - 1);
    let n: i64 = n.parse().map_err(|_| AccessError::Invalid("duration"))?;
    let factor = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        _ => return Err(AccessError::Invalid("duration")),
    };
    let seconds = n
        .checked_mul(factor)
        .filter(|n| (1..=315_360_000).contains(n))
        .ok_or(AccessError::Invalid("duration"))?;
    Ok(Utc::now() + Duration::seconds(seconds))
}
pub async fn resolve(
    a: &Access,
    tx: &DatabaseTransaction,
    value: &str,
) -> Result<String, AccessError> {
    if value.starts_with("vk-") {
        validation::id(value)?;
        return Ok(value.into());
    }
    let hash = if value.starts_with("sk-") {
        digest(value)
    } else {
        value.to_owned()
    };
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AccessError::Missing);
    }
    let record = a
        .store
        .get_in(tx, "key_hash", &hash)
        .await?
        .ok_or(AccessError::Missing)?;
    record
        .data
        .as_str()
        .map(str::to_owned)
        .ok_or(AccessError::Storage)
}
pub(crate) async fn lookup(a: &Access, value: &str) -> Result<RecordData, AccessError> {
    let tx = a.store.db().begin().await?;
    let id = resolve(a, &tx, value).await?;
    let item = a
        .store
        .get_in(&tx, "keys", &id)
        .await?
        .ok_or(AccessError::Missing)?;
    tx.commit().await?;
    Ok(item)
}
/// Binds a new bearer to the key and records its hint; the caller saves `key` afterwards.
pub async fn mint(
    a: &Access,
    tx: &DatabaseTransaction,
    key: &mut VirtualKeyData,
    supplied: Option<String>,
) -> Result<String, AccessError> {
    let token = match supplied {
        Some(token)
            if token.strip_prefix("sk-").is_some_and(|body| {
                (43..=128).contains(&body.len())
                    && body
                        .bytes()
                        .all(|x| x.is_ascii_alphanumeric() || matches!(x, b'-' | b'_'))
            }) =>
        {
            token
        }
        Some(_) => return Err(AccessError::Invalid("key format")),
        None => format!("sk-{}", secret()?),
    };
    let hash = digest(&token);
    let old = a.store.get_in(tx, "key_binding", &key.id).await?;
    if let Some(old) = &old {
        let old_hash = old.data.as_str().ok_or(AccessError::Storage)?;
        if let Some(row) = a.store.get_in(tx, "key_hash", old_hash).await? {
            a.store
                .delete_in(tx, "key_hash", old_hash, row.version)
                .await?;
        }
    }
    a.store
        .put_in(
            tx,
            "key_binding",
            &key.id,
            json!(hash),
            old.map(|r| r.version),
        )
        .await?;
    a.store
        .put_in(tx, "key_hash", &hash, json!(key.id), None)
        .await?;
    key.secret_hint = Some(bochi_ai_wire_keys::secret_hint(&token));
    Ok(token)
}
pub fn apply(key: &mut VirtualKeyData, input: VirtualKeyFields) -> Result<(), AccessError> {
    if let Some(alias) = input.key_alias {
        key.key_alias = alias
    }
    if let Some(team) = input.team_id {
        key.team_id = team
    }
    if let Some(models) = input.models {
        key.models = models
    }
    if let Some(budget) = input.max_budget {
        key.max_budget = budget
    }
    if let Some(budget) = input.budget_id {
        key.budget_id = budget
    }
    if let Some(duration) = input.duration {
        key.expires = Some(expiry(&duration)?);
    }
    if let Some(expires) = input.expires {
        key.expires = expires
    }
    if let Some(user) = input.user_id {
        key.user_id = user;
    }
    if let Some(blocked) = input.blocked {
        key.blocked = blocked;
    }
    crate::key::validate_key(key)
}
pub async fn ensure_owner(
    a: &Access,
    tx: &DatabaseTransaction,
    key: &VirtualKeyData,
) -> Result<(), AccessError> {
    if let Some(id) = &key.budget_id {
        let budget = a
            .store
            .get_in(tx, "budgets", id)
            .await?
            .ok_or(AccessError::Invalid("budget"))?;
        if budget.data["archived"] == true {
            return Err(AccessError::Invalid("archived budget"));
        }
    }
    let team = a.store.get_in(tx, "teams", &key.team_id).await?;
    if team.as_ref().is_some_and(|t| t.data["blocked"] == true) {
        return Err(AccessError::Forbidden);
    }
    if team.is_none() {
        if key.team_id != "default" {
            return Err(AccessError::Invalid("team"));
        }
        let team = Team {
            team_id: "default".into(),
            team_alias: "Default".into(),
            models: vec!["*".into()],
            max_budget: None,
            budget_id: None,
            members_with_roles: vec![],
            blocked: false,
        };
        a.store
            .put_in(tx, "teams", "default", json!(team), None)
            .await?;
    }
    if let Some(owner) = &key.user_id {
        if a.store.get_in(tx, "users", owner).await?.is_none() {
            let user = crate::team::User {
                user_id: owner.clone(),
                user_role: bochi_ai_wire_session::ConsoleRole::Member,
                team_id: Some(key.team_id.clone()),
                disabled: false,
                user_email: None,
                user_alias: None,
            };
            a.store
                .put_in(tx, "users", owner, json!(user), None)
                .await?;
            crate::team::sync_team_membership_in(
                &a.store,
                tx,
                owner,
                None,
                Some(&key.team_id),
                &bochi_ai_wire_session::ConsoleRole::Member,
            )
            .await?;
        }
        a.ensure_owner(tx, key).await?;
    }
    Ok(())
}
