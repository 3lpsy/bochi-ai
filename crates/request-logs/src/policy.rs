use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_policy::GatewaySettingsConfigData;
use chrono::Utc;
use sea_orm::ConnectionTrait;
use validator::Validate;

#[derive(Clone, Copy)]
pub struct CapturePolicy {
    pub(crate) captured_at: i64,
    pub(crate) archive_days: u16,
    pub(crate) prune_days: u16,
}

async fn settings(
    store: &RecordStore,
    db: &impl ConnectionTrait,
) -> Result<GatewaySettingsConfigData, StoreError> {
    let Some(row) = store.get_in(db, "settings", "gateway").await? else {
        return Ok(GatewaySettingsConfigData::default());
    };
    let settings: GatewaySettingsConfigData =
        serde_json::from_value(row.data).map_err(|_| StoreError::Invalid)?;
    settings.validate().map_err(|_| StoreError::Invalid)?;
    Ok(settings)
}

pub async fn validate_override(
    store: &RecordStore,
    db: &impl ConnectionTrait,
    model: &ModelDeploymentConfigData,
) -> Result<(), StoreError> {
    if model.full_request_archive_days.is_none() && model.full_request_prune_days.is_none() {
        return Ok(());
    }
    let global = settings(store, db).await?;
    let prune = model
        .full_request_prune_days
        .unwrap_or(global.full_request_prune_days);
    if prune > global.full_request_prune_days
        || model
            .full_request_archive_days
            .is_some_and(|days| days > global.full_request_archive_days || days > prune)
    {
        return Err(StoreError::Invalid);
    }
    Ok(())
}

pub async fn policy(
    store: &RecordStore,
    model: &ModelDeploymentConfigData,
) -> Result<Option<CapturePolicy>, StoreError> {
    if model.full_request_logging == Some(false) {
        return Ok(None);
    }
    let global = settings(store, store.db()).await?;
    if !global.full_request_logging {
        return Ok(None);
    }
    let (archive, prune) = periods(&global, Some(model));
    Ok(Some(CapturePolicy {
        captured_at: Utc::now().timestamp_millis(),
        archive_days: archive,
        prune_days: prune,
    }))
}

pub(super) async fn current_in(
    store: &RecordStore,
    db: &impl ConnectionTrait,
    alias: &str,
) -> Result<(u16, u16), StoreError> {
    let global = settings(store, db).await?;
    let model: Option<ModelDeploymentConfigData> = store
        .get_in(db, "models", alias)
        .await?
        .map(|r| serde_json::from_value(r.data))
        .transpose()
        .map_err(|_| StoreError::Invalid)?;
    Ok(periods(&global, model.as_ref()))
}

fn periods(
    global: &GatewaySettingsConfigData,
    model: Option<&ModelDeploymentConfigData>,
) -> (u16, u16) {
    let prune = model
        .and_then(|m| m.full_request_prune_days)
        .unwrap_or(global.full_request_prune_days)
        .min(global.full_request_prune_days);
    let archive = model
        .and_then(|m| m.full_request_archive_days)
        .unwrap_or(global.full_request_archive_days)
        .min(global.full_request_archive_days)
        .min(prune);
    (archive, prune)
}
