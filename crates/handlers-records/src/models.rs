use crate::deployment_bindings::{reclaim_stale_deployment_ids, release_detached_providers};
use axum::http::StatusCode;
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_meta::{RecordData, is_catalog_id, is_valid_id};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_providers::ProviderKind;
use sea_orm::DatabaseTransaction;
use serde::Deserialize;
use serde_json::Value;
use validator::Validate;

fn is_subscription_provider(row: &RecordData) -> bool {
    ProviderKind::deserialize(&row.data["kind"]).is_ok_and(|kind| kind != ProviderKind::Compatible)
}

async fn ensure_provider_claimable(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    alias: &str,
    target_key: &str,
    provider_id: &str,
    team: &str,
) -> Result<(), Error> {
    for row in store.list_in(tx, "models").await? {
        if row.id == alias {
            continue;
        }
        let points_here = row.data["target"] == target_key || row.data["target"] == provider_id;
        if points_here && row.data["resource_team"].as_str() != Some(team) {
            return Err(Error::new(
                StatusCode::CONFLICT,
                "provider is already used by a shared model",
            ));
        }
    }
    for row in store.list_in(tx, "pools").await? {
        if row.data["fallback"] == provider_id || row.data["provider"] == provider_id {
            return Err(Error::new(
                StatusCode::CONFLICT,
                "provider is already used by a subscription pool",
            ));
        }
    }
    Ok(())
}

async fn release_unused_target_owner(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    target_key: &str,
) -> Result<(), Error> {
    let Some(owner) = store.get_in(tx, "target_owner", target_key).await? else {
        return Ok(());
    };
    let still_claimed = store
        .list_in(tx, "models")
        .await?
        .into_iter()
        .any(|row| row.data["target"] == target_key && row.data["resource_team"].is_string());
    if !still_claimed {
        store
            .delete_in(tx, "target_owner", &owner.id, owner.version)
            .await?;
    }
    Ok(())
}

pub async fn write_model_in(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    alias: &str,
    model: ModelDeploymentConfigData,
    expected: Option<i64>,
) -> Result<RecordData, Error> {
    if !is_valid_id(alias) {
        return Err(Error::bad("invalid model alias"));
    }
    model
        .validate()
        .map_err(|_| Error::bad("invalid model limits or fields"))?;
    bochi_ai_request_logs::validate_override(store, tx, &model)
        .await
        .map_err(|error| match error {
            StoreError::Invalid => Error::bad("model retention must fit within gateway retention and archive by its prune deadline"),
            other => other.into(),
        })?;
    let (kind, target) = match model.target.split_once(':') {
        Some(("provider", id)) => ("providers", id),
        Some(("pool", id)) => ("pools", id),
        _ => {
            return Err(Error::bad(
                "use provider:<id> or pool:<id> as the model target",
            ));
        }
    };
    if !is_catalog_id(target) {
        return Err(Error::bad("model target does not exist"));
    }
    let Some(target_row) = store.get_in(tx, kind, target).await? else {
        return Err(Error::bad("model target does not exist"));
    };
    // Routing sends only compatible providers direct; a subscription must go through a pool.
    if kind == "providers" && is_subscription_provider(&target_row) {
        return Err(Error::bad(
            "Subscription providers serve models through a pool. Choose a pool as the target.",
        ));
    }
    let previous = if expected.is_some() {
        store.get_in(tx, "models", alias).await?
    } else {
        None
    };
    let owner = store.get_in(tx, "target_owner", &model.target).await?;
    if let Some(team) = &model.resource_team {
        if !is_valid_id(team)
            || kind != "providers"
            || store.get_in(tx, "teams", team).await?.is_none()
        {
            return Err(Error::bad(
                "resource access requires a team and a dedicated provider",
            ));
        }
        match owner {
            Some(binding) if binding.data.as_str() != Some(team) => {
                return Err(Error::bad("provider belongs to another team"));
            }
            None => {
                ensure_provider_claimable(store, tx, alias, &model.target, target, team).await?;
                store
                    .put_in(
                        tx,
                        "target_owner",
                        &model.target,
                        Value::String(team.clone()),
                        None,
                    )
                    .await?;
            }
            Some(_) => {}
        }
    } else if owner.is_some() {
        return Err(Error::bad("provider is reserved to a team"));
    }
    let data = serde_json::to_value(&model).map_err(|_| Error::bad("invalid model"))?;
    let row = store.put_in(tx, "models", alias, data, expected).await?;
    if let Some(old_target) = previous
        .as_ref()
        .filter(|prev| prev.data["resource_team"].is_string())
        .and_then(|prev| prev.data["target"].as_str())
        .filter(|old_target| *old_target != model.target)
    {
        release_unused_target_owner(store, tx, old_target).await?;
    }
    if model.full_request_archive_days.is_some() || model.full_request_prune_days.is_some() {
        bochi_ai_request_logs::tighten_in(
            tx,
            Some(alias),
            model.full_request_archive_days.unwrap_or(3650),
            model.full_request_prune_days.unwrap_or(3650),
        )
        .await?;
    }
    if expected.is_none() {
        reclaim_stale_deployment_ids(store, tx, alias).await?;
        if store.get_in(tx, "deployment_ids", alias).await?.is_some() {
            return Err(StoreError::Conflict.into());
        }
    } else {
        release_detached_providers(store, tx, &row, &model.target).await?;
    }
    Ok(row)
}

pub async fn delete_model_in(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    model: &RecordData,
) -> Result<(), Error> {
    store
        .delete_in(tx, "models", &model.id, model.version)
        .await?;
    if model.data["resource_team"].is_string()
        && let Some(old_target) = model.data["target"].as_str()
    {
        release_unused_target_owner(store, tx, old_target).await?;
    }
    reclaim_stale_deployment_ids(store, tx, &model.id).await?;
    Ok(())
}
