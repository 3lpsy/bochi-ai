use super::deployment::{self, Operation};
use axum::{Json, extract::State};
use bochi_ai_handlers_records::{delete_model_in, reclaim_stale_deployment_ids};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::is_valid_id;
use bochi_ai_wire_models::litellm::{
    LiteLlmDeploymentData, LiteLlmDeploymentDeleteData, LiteLlmDeploymentDeleteResultData,
    LiteLlmDeploymentStoreData, LiteLlmDeploymentUpdateData,
};

pub async fn create(
    State(s): State<RecordStore>,
    Json(v): Json<LiteLlmDeploymentStoreData>,
) -> Result<Json<LiteLlmDeploymentData>, Error> {
    deployment::save(&s, v.0, Operation::Create).await.map(Json)
}
pub async fn update(
    State(s): State<RecordStore>,
    Json(v): Json<LiteLlmDeploymentUpdateData>,
) -> Result<Json<LiteLlmDeploymentData>, Error> {
    deployment::save(&s, v.0, Operation::Update).await.map(Json)
}
pub async fn delete(
    State(s): State<RecordStore>,
    Json(v): Json<LiteLlmDeploymentDeleteData>,
) -> Result<Json<LiteLlmDeploymentDeleteResultData>, Error> {
    if !is_valid_id(&v.id) {
        return Err(Error::bad("invalid model alias or deployment ID"));
    }
    let tx = s.begin_write().await?;
    let binding = s.get_in(&tx, "deployment_ids", &v.id).await?;
    let alias = match &binding {
        Some(binding) => binding.data["alias"].as_str().ok_or_else(Error::database)?,
        None => &v.id,
    };
    if alias != v.id && s.get_in(&tx, "models", &v.id).await?.is_some() {
        return Err(Error::bad(
            "deployment ID is also an existing model alias; use the native model route",
        ));
    }
    let model = s.get_in(&tx, "models", alias).await?.filter(|model| {
        binding
            .as_ref()
            .is_none_or(|r| r.data["incarnation"] == model.incarnation)
    });
    if let Some(model) = model {
        delete_model_in(&s, &tx, &model).await?;
    } else if !reclaim_stale_deployment_ids(&s, &tx, alias).await? {
        return Err(Error::missing());
    }
    tx.commit().await.map_err(|_| Error::database())?;
    Ok(Json(LiteLlmDeploymentDeleteResultData {
        id: v.id,
        deleted: true,
    }))
}
