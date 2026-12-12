use crate::Error;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{self as subscriptions, Transport};
use bochi_ai_wire_pools::{PoolPreviewData, PoolPreviewParams};
use bochi_ai_wire_providers::ProviderCredentialUpdateData;
use bochi_ai_wire_providers::{ProviderConnectionTestData, ProviderCredentialUpdateResultData};

pub async fn set_token(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Json(body): Json<ProviderCredentialUpdateData>,
) -> Result<Json<ProviderCredentialUpdateResultData>, Error> {
    subscriptions::set_provider_token(&store, &id, &body.token).await?;
    Ok(Json(ProviderCredentialUpdateResultData::Configured))
}
pub async fn test_provider(
    Extension(transport): Extension<Transport>,
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<ProviderConnectionTestData>, Error> {
    subscriptions::test_provider(&store, &id, &transport).await?;
    Ok(Json(ProviderConnectionTestData::Connected))
}
pub async fn preview_pool(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Query(params): Query<PoolPreviewParams>,
) -> Result<Json<PoolPreviewData>, Error> {
    Ok(Json(
        subscriptions::preview_pool(&store, &id, &params).await?,
    ))
}
