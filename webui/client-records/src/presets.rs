use bochi_ai_webui_client::{ApiError, get};
use bochi_ai_wire_models::ModelPresetData;

/// Known models whose limits and list prices start the Add Model form.
pub async fn list() -> Result<Vec<ModelPresetData>, ApiError> {
    get("/api/admin/model-presets").await
}
