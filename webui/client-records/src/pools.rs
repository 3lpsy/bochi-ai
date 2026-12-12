use bochi_ai_webui_client::{ApiError, get_with_params, segment, write_json};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_pools::{
    PoolPreviewData, PoolPreviewParams, SubscriptionPoolData, SubscriptionPoolStoreData,
    SubscriptionPoolUpdateData,
};

const PATH: &str = "/api/admin/records/pools";

pub async fn list(params: &RecordListParams) -> Result<Vec<SubscriptionPoolData>, ApiError> {
    get_with_params(PATH, params).await
}
/// Every record, for pickers.
pub async fn choices() -> Result<Vec<SubscriptionPoolData>, ApiError> {
    crate::records::choices(PATH).await
}
pub async fn create(input: &SubscriptionPoolStoreData) -> Result<SubscriptionPoolData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
pub async fn update(
    id: &str,
    input: &SubscriptionPoolUpdateData,
) -> Result<SubscriptionPoolData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &format!("{PATH}/{}", segment(id)), input).await
}

pub async fn preview(id: &str, params: &PoolPreviewParams) -> Result<PoolPreviewData, ApiError> {
    get_with_params(&format!("/api/admin/pools/{}/preview", segment(id)), params).await
}

pub async fn get(id: &str) -> Result<SubscriptionPoolData, ApiError> {
    bochi_ai_webui_client::get(&format!("{PATH}/{}", segment(id))).await
}

pub async fn remove(id: &str, version: i64) -> Result<(), ApiError> {
    bochi_ai_webui_client::delete_with_params(
        &format!("{PATH}/{}", segment(id)),
        &bochi_ai_wire_meta::RecordDeleteParams { version },
    )
    .await
}
