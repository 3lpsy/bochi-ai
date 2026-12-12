use axum::http::StatusCode;
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use sea_orm::DatabaseTransaction;

/// Names every record that points at `kind/id`, as "model <id>", "pool <id>" or "account <id>".
pub(super) async fn references(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    kind: &str,
    id: &str,
) -> Result<Vec<String>, Error> {
    let target = match kind {
        "providers" => format!("provider:{id}"),
        "pools" => format!("pool:{id}"),
        "subscriptions" => String::new(),
        _ => return Ok(Vec::new()),
    };
    let mut found = Vec::new();
    if !target.is_empty() {
        for row in store.list_in(tx, "models").await? {
            if row.data["target"] == target || row.data["target"] == id {
                found.push(format!("model {}", row.id));
            }
        }
    }
    if kind == "providers" {
        for row in store.list_in(tx, "subscriptions").await? {
            if row.data["provider"] == id {
                found.push(format!("account {}", row.id));
            }
        }
    }
    if kind == "pools" {
        return Ok(found);
    }
    for row in store.list_in(tx, "pools").await? {
        let uses = match kind {
            "providers" => row.data["provider"] == id || row.data["fallback"] == id,
            _ => row.data["members"]
                .as_array()
                .is_some_and(|members| members.iter().any(|m| m["account"] == id)),
        };
        if uses {
            found.push(format!("pool {}", row.id));
        }
    }
    Ok(found)
}

pub(super) async fn is_referenced(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    kind: &str,
    id: &str,
) -> Result<bool, Error> {
    Ok(!references(store, tx, kind, id).await?.is_empty())
}

pub(super) async fn erase(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    kind: &str,
    row: &RecordData,
) -> Result<(), Error> {
    let kinds: &[&str] = match kind {
        "providers" => &["provider_secret"],
        "subscriptions" => &["sub_secret", "sub_quota"],
        "pools" => &["pool_cursor"],
        _ => &[],
    };
    for &related in kinds {
        if let Some(item) = store.get_in(tx, related, &row.incarnation).await? {
            store.delete_in(tx, related, &item.id, item.version).await?;
        }
    }
    let owner_key = match kind {
        "providers" => Some(format!("provider:{}", row.id)),
        "pools" => Some(format!("pool:{}", row.id)),
        _ => None,
    };
    if let Some(target_key) = owner_key
        && let Some(owner) = store.get_in(tx, "target_owner", &target_key).await?
    {
        store
            .delete_in(tx, "target_owner", &owner.id, owner.version)
            .await?;
    }
    store.delete_in(tx, kind, &row.id, row.version).await?;
    Ok(())
}

pub(crate) async fn record(
    store: &RecordStore,
    kind: &str,
    id: &str,
    version: i64,
) -> Result<(), Error> {
    let tx = store.begin_write().await?;
    let row = store
        .get_in(&tx, kind, id)
        .await?
        .ok_or_else(Error::missing)?;
    if row.version != version {
        return Err(Error::new(
            StatusCode::CONFLICT,
            "record changed; refresh and try again",
        ));
    }
    let blocked_by = references(store, &tx, kind, id).await?;
    if !blocked_by.is_empty() {
        return Err(Error::in_use(blocked_by));
    }
    if kind == "models" {
        crate::delete_model_in(store, &tx, &row).await?;
    } else {
        erase(store, &tx, kind, &row).await?;
    }
    tx.commit().await.map_err(|_| Error::database())
}
