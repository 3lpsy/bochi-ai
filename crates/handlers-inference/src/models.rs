use axum::{
    Json,
    extract::{Path, State},
};
use bochi_ai_extractors::ModelCaller;
use bochi_ai_gateway::{Failure, Gateway, get_model};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::{Value, json};
pub async fn list(
    State(g): State<Gateway>,
    ModelCaller { key, .. }: ModelCaller,
) -> Result<Json<Value>, Failure> {
    let mut data = Vec::new();
    for r in g.store().list("models").await? {
        if bochi_ai_guards::is_model_allowed(&key.allowed_models, &r.id)
            && let Ok(m) = serde_json::from_value::<ModelDeploymentConfigData>(r.data)
            && m.enabled
            && m.resource_team.as_ref().is_none_or(|t| t == &key.team_id)
        {
            data.push(json!({"id":r.id,"object":"model","created":0,"owned_by":"gateway"}));
        }
    }
    Ok(Json(json!({"object":"list","data":data})))
}

pub async fn detail(
    State(g): State<Gateway>,
    Path(alias): Path<String>,
    ModelCaller { key, .. }: ModelCaller,
) -> Result<Json<Value>, Failure> {
    if !bochi_ai_guards::is_model_allowed(&key.allowed_models, &alias) {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    let m = get_model(&g, &alias).await?;
    if m.resource_team.is_some_and(|team| team != key.team_id) {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    Ok(Json(
        json!({"id":alias,"object":"model","created":0,"owned_by":"gateway"}),
    ))
}
