use bochi_ai_webui_client::{ApiError, get_with_params, segment, write_json};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_models::{
    ModelDeploymentData, ModelDeploymentStoreData, ModelDeploymentUpdateData,
};

const PATH: &str = "/api/admin/records/models";

pub async fn list(params: &RecordListParams) -> Result<Vec<ModelDeploymentData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn choices() -> Result<Vec<ModelDeploymentData>, ApiError> {
    crate::records::choices(PATH).await
}
pub async fn create(input: &ModelDeploymentStoreData) -> Result<ModelDeploymentData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
pub async fn update(
    id: &str,
    input: &ModelDeploymentUpdateData,
) -> Result<ModelDeploymentData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &format!("{PATH}/{}", segment(id)), input).await
}

pub async fn get(id: &str) -> Result<ModelDeploymentData, ApiError> {
    bochi_ai_webui_client::get(&format!("{PATH}/{}", segment(id))).await
}

pub async fn remove(id: &str, version: i64) -> Result<(), ApiError> {
    bochi_ai_webui_client::delete_with_params(
        &format!("{PATH}/{}", segment(id)),
        &bochi_ai_wire_meta::RecordDeleteParams { version },
    )
    .await
}
