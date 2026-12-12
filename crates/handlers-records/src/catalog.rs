use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use bochi_ai_handlers_shared::{Error, StoredDocument};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{
    RecordData, RecordDeleteParams, RecordFields, RecordListParams, RecordStoreData,
    RecordUpdateData, is_catalog_id, is_valid_id,
};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_providers::ProviderConfigData;
use serde::{Deserialize, de::IgnoredAny};
use serde_json::Value;

use bochi_ai_wire_policy::{GatewaySettingsConfigData, TeamPolicyConfigData};
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use bochi_ai_wire_subscriptions::{PoolMovesData, SubscriptionAccountConfigData};
pub trait CatalogResource: RecordFields + Send + Sync + 'static {
    const COLLECTION: &'static str;
    const INVALID_FIELDS: &'static str;
}
impl CatalogResource for ProviderConfigData {
    const COLLECTION: &'static str = "providers";
    const INVALID_FIELDS: &'static str = "invalid provider, subscription or pool configuration";
}
impl CatalogResource for ModelDeploymentConfigData {
    const COLLECTION: &'static str = "models";
    const INVALID_FIELDS: &'static str = "invalid fields";
}

impl CatalogResource for SubscriptionAccountConfigData {
    const COLLECTION: &'static str = "subscriptions";
    const INVALID_FIELDS: &'static str = "invalid provider, subscription or pool configuration";
}
impl CatalogResource for SubscriptionPoolConfigData {
    const COLLECTION: &'static str = "pools";
    const INVALID_FIELDS: &'static str = "invalid provider, subscription or pool configuration";
}
impl CatalogResource for TeamPolicyConfigData {
    const COLLECTION: &'static str = "policies";
    const INVALID_FIELDS: &'static str = "invalid fields";
}
impl CatalogResource for GatewaySettingsConfigData {
    const COLLECTION: &'static str = "settings";
    const INVALID_FIELDS: &'static str = "invalid settings";
}

// Malformed configuration gets a management API error. Axum rejects malformed envelopes.
#[derive(Deserialize)]
#[serde(untagged, bound(deserialize = "T: CatalogResource"))]
pub enum CatalogFields<T> {
    Valid(StoredDocument<T>),
    Invalid(IgnoredAny),
}
impl<T: CatalogResource> CatalogFields<T> {
    fn into_value(self, id: &str) -> Result<Value, Error> {
        let valid = match T::COLLECTION {
            "providers" | "subscriptions" | "pools" => is_catalog_id(id),
            _ => is_valid_id(id),
        };
        if !valid {
            return Err(Error::bad("invalid record identifier"));
        }
        match self {
            Self::Valid(fields) => Ok(fields.into_value()),
            Self::Invalid(_) => Err(Error::bad(T::INVALID_FIELDS)),
        }
    }
}

type CatalogRecord<T> = RecordData<StoredDocument<T>>;

fn response<T: CatalogResource>(row: RecordData) -> Result<CatalogRecord<T>, Error> {
    Ok(RecordData {
        id: row.id,
        version: row.version,
        incarnation: row.incarnation,
        data: StoredDocument::checked(row.data).map_err(|_| Error::database())?,
    })
}
pub async fn list<T: CatalogResource>(
    State(store): State<RecordStore>,
    Query(params): Query<RecordListParams>,
) -> Result<Json<Vec<CatalogRecord<T>>>, Error> {
    let (limit, offset, search) = crate::records::list_bounds(params, 1000)?;
    let rows = bochi_ai_queries::page(store.db(), T::COLLECTION, limit, offset, search.as_deref())
        .await
        .map_err(|_| Error::database())?;
    rows.into_iter()
        .map(response)
        .collect::<Result<_, _>>()
        .map(Json)
}
pub async fn get<T: CatalogResource>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<CatalogRecord<T>>, Error> {
    let row = store
        .get(T::COLLECTION, &id)
        .await?
        .ok_or_else(Error::missing)?;
    response(row).map(Json)
}
pub async fn create<T: CatalogResource>(
    State(store): State<RecordStore>,
    Json(body): Json<RecordStoreData<CatalogFields<T>>>,
) -> Result<(StatusCode, Json<CatalogRecord<T>>), Error> {
    let fields = body.data.into_value(&body.id)?;
    let row = crate::records::write(&store, T::COLLECTION, &body.id, fields, None).await?;
    Ok((StatusCode::CREATED, Json(response(row)?)))
}
pub async fn update<T: CatalogResource>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Json(body): Json<RecordUpdateData<CatalogFields<T>>>,
) -> Result<Json<CatalogRecord<T>>, Error> {
    if body.version < 1 {
        return Err(Error::bad("version must be at least 1"));
    }
    let fields = body.data.into_value(&id)?;
    let row = crate::records::write(&store, T::COLLECTION, &id, fields, Some(body.version)).await?;
    response(row).map(Json)
}
/// An edited account, with the pools its plan change left and joined.
#[derive(serde::Serialize)]
pub struct SavedAccount {
    #[serde(flatten)]
    record: CatalogRecord<SubscriptionAccountConfigData>,
    #[serde(skip_serializing_if = "PoolMovesData::is_empty")]
    pool_moves: PoolMovesData,
}
pub async fn update_account(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Json(body): Json<RecordUpdateData<CatalogFields<SubscriptionAccountConfigData>>>,
) -> Result<Json<SavedAccount>, Error> {
    if body.version < 1 {
        return Err(Error::bad("version must be at least 1"));
    }
    let fields = body.data.into_value(&id)?;
    let collection = SubscriptionAccountConfigData::COLLECTION;
    let (row, pool_moves) =
        crate::records::write_moving(&store, collection, &id, fields, Some(body.version)).await?;
    Ok(Json(SavedAccount {
        record: response(row)?,
        pool_moves,
    }))
}
pub async fn remove<T: CatalogResource>(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Query(params): Query<RecordDeleteParams>,
) -> Result<StatusCode, Error> {
    if params.version < 1 {
        return Err(Error::bad("version must be at least 1"));
    }
    crate::settings::remove(&store, T::COLLECTION, &id, params.version).await?;
    Ok(StatusCode::NO_CONTENT)
}
