use axum::Json;
use bochi_ai_handlers_shared::Error;
use bochi_ai_wire_models::ModelPresetData;

/// The checked-in model presets for the Add Model form.
pub async fn model_presets() -> Result<Json<Vec<ModelPresetData>>, Error> {
    let presets = bochi_ai_model_presets::presets().map_err(|_| Error::database())?;
    Ok(Json(presets.to_vec()))
}
