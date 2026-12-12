use bochi_ai_webui_client::{ApiError, get_with_params, segment, write_json};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_policy::{
    GatewaySettingsData, GatewaySettingsStoreData, GatewaySettingsUpdateData,
};

const PATH: &str = "/api/admin/records/settings";

pub async fn list(params: &RecordListParams) -> Result<Vec<GatewaySettingsData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn create(input: &GatewaySettingsStoreData) -> Result<GatewaySettingsData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
pub async fn update(
    id: &str,
    input: &GatewaySettingsUpdateData,
) -> Result<GatewaySettingsData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &format!("{PATH}/{}", segment(id)), input).await
}
