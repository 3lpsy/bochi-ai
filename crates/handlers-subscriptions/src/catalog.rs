use crate::Error;
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{self as subscriptions, Transport};
use bochi_ai_wire_providers::{ProviderCatalogEntryData, ProviderModelsData};

pub async fn provider_catalog() -> Json<Vec<ProviderCatalogEntryData>> {
    Json(bochi_ai_provider_catalog::entries())
}

pub async fn provider_models(
    Extension(transport): Extension<Transport>,
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<ProviderModelsData>, Error> {
    Ok(Json(
        subscriptions::provider_models(&store, &id, &transport).await?,
    ))
}
