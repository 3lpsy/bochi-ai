use bochi_ai_handlers_records::{reclaim_stale_deployment_ids, write_model_in};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_meta::{is_catalog_id, is_reserved_id, is_valid_id};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_models::litellm::{
    LiteLlmDeploymentData, LiteLlmDeploymentFields, LiteLlmDeploymentIdData,
    LiteLlmUpstreamModelData,
};
use sea_orm::DatabaseTransaction;
use serde_json::json;

pub(super) enum Operation {
    Create,
    Update,
}

fn rate(params: Option<f64>, info: Option<f64>, previous: i64) -> Result<i64, Error> {
    if let (Some(a), Some(b)) = (params, info)
        && a != b
    {
        return Err(Error::bad(
            "conflicting token prices in litellm_params and model_info",
        ));
    }
    let Some(rate) = params.or(info) else {
        return Ok(previous);
    };
    let micros = rate * 1e12;
    if !micros.is_finite() || !(0.0..=1e9).contains(&micros) {
        return Err(Error::bad("invalid token price"));
    }
    Ok(micros.round() as i64)
}

async fn target(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    name: &str,
) -> Result<String, Error> {
    if name.starts_with("provider:") || name.starts_with("pool:") {
        return Ok(name.into());
    }
    if !is_catalog_id(name) {
        return Err(Error::bad("invalid deployment target"));
    }
    match (
        store.get_in(tx, "providers", name).await?.is_some(),
        store.get_in(tx, "pools", name).await?.is_some(),
    ) {
        (true, false) => Ok(format!("provider:{name}")),
        (false, true) => Ok(format!("pool:{name}")),
        (true, true) => Err(Error::bad(
            "ambiguous target; specify provider:<id> or pool:<id>",
        )),
        (false, false) => Err(Error::bad(
            "select an existing provider or pool as the target",
        )),
    }
}

pub(super) async fn save(
    store: &RecordStore,
    request: LiteLlmDeploymentFields,
    operation: Operation,
) -> Result<LiteLlmDeploymentData, Error> {
    let info = request.model_info.unwrap_or_default();
    let params = request.litellm_params;
    if params.api_base.is_some() || params.api_key.is_some() {
        return Err(Error::bad(
            "configure the provider endpoint and credentials in the provider catalog, then pass its target",
        ));
    }
    let id = info
        .id
        .as_deref()
        .or(request.model_name.as_deref())
        .filter(|id| is_valid_id(id))
        .ok_or(Error::bad("supply a valid model_name or model_info.id"))?;
    let tx = store.begin_write().await?;
    let binding = match operation {
        Operation::Create => None,
        Operation::Update => store.get_in(&tx, "deployment_ids", id).await?,
    };
    let alias = request
        .model_name
        .as_deref()
        .or_else(|| binding.as_ref()?.data["alias"].as_str())
        .unwrap_or(id);
    if !is_valid_id(alias) || binding.as_ref().is_some_and(|r| r.data["alias"] != alias) {
        return Err(Error::bad("invalid model alias for deployment ID"));
    }
    if matches!(operation, Operation::Create) && (is_reserved_id(id) || is_reserved_id(alias)) {
        return Err(Error::bad("\"new\" is reserved; choose another identifier"));
    }
    if id != alias && store.get_in(&tx, "models", id).await?.is_some() {
        return Err(Error::bad("deployment ID is also an existing model alias"));
    }
    let existing = store.get_in(&tx, "models", alias).await?;
    match operation {
        Operation::Create if existing.is_some() => {
            return Err(StoreError::Conflict.into());
        }
        Operation::Update if existing.is_none() || (id != alias && binding.is_none()) => {
            return Err(Error::missing());
        }
        _ => {}
    }
    if binding.as_ref().is_some_and(|r| {
        existing
            .as_ref()
            .is_none_or(|m| r.data["incarnation"] != m.incarnation)
    }) {
        return Err(Error::missing());
    }
    let previous = existing
        .as_ref()
        .map(|r| serde_json::from_value::<ModelDeploymentConfigData>(r.data.clone()))
        .transpose()
        .map_err(|_| Error::database())?;
    let raw = params
        .model
        .as_deref()
        .or_else(|| previous.as_ref().map(|m| m.upstream_model.as_str()))
        .ok_or(Error::bad("litellm_params.model is required"))?;
    let old_target = previous.as_ref().map(|m| m.target.as_str());
    let (selected, upstream) = match params.target.as_deref().or(old_target) {
        Some(name) => (name, raw),
        None => raw.split_once('/').ok_or(Error::bad(
            "supply target or an existing target prefix in model",
        ))?,
    };
    let target = target(store, &tx, selected).await?;
    let resource_team = previous.as_ref().and_then(|m| m.resource_team.clone());
    if let Some(team) = &resource_team
        && old_target != Some(target.as_str())
        && store
            .get_in(&tx, "target_owner", &target)
            .await?
            .is_none_or(|owner| owner.data != team.as_str())
    {
        return Err(Error::bad(
            "changing provider ownership requires a native model edit",
        ));
    }
    let model = ModelDeploymentConfigData {
        target,
        upstream_model: upstream.into(),
        full_request_logging: previous.as_ref().and_then(|m| m.full_request_logging),
        full_request_archive_days: previous.as_ref().and_then(|m| m.full_request_archive_days),
        full_request_prune_days: previous.as_ref().and_then(|m| m.full_request_prune_days),
        enabled: previous.as_ref().is_none_or(|m| m.enabled),
        resource_team,
        max_output_tokens: params
            .max_tokens
            .unwrap_or_else(|| previous.as_ref().map_or(4096, |m| m.max_output_tokens)),
        timeout_seconds: params
            .timeout
            .unwrap_or_else(|| previous.as_ref().map_or(120, |m| m.timeout_seconds)),
        max_input_tokens: previous.as_ref().map_or(128000, |m| m.max_input_tokens),
        request_micros: previous.as_ref().map_or(0, |m| m.request_micros),
        cached_input_micros_per_million: previous
            .as_ref()
            .and_then(|m| m.cached_input_micros_per_million),
        long_context: previous.as_ref().and_then(|m| m.long_context),
        capabilities: previous
            .as_ref()
            .map(|m| m.capabilities.clone())
            .unwrap_or_default(),
        input_micros_per_million: rate(
            params.input_cost_per_token,
            info.input_cost_per_token,
            previous.as_ref().map_or(0, |m| m.input_micros_per_million),
        )?,
        output_micros_per_million: rate(
            params.output_cost_per_token,
            info.output_cost_per_token,
            previous.as_ref().map_or(0, |m| m.output_micros_per_million),
        )?,
    };
    let row = write_model_in(
        store,
        &tx,
        alias,
        model,
        existing.as_ref().map(|r| r.version),
    )
    .await?;
    if matches!(operation, Operation::Create) && id != alias {
        if let Some(old) = store.get_in(&tx, "deployment_ids", id).await? {
            let old_alias = old.data["alias"].as_str().ok_or_else(Error::database)?;
            reclaim_stale_deployment_ids(store, &tx, old_alias).await?;
        }
        store
            .put_in(
                &tx,
                "deployment_ids",
                id,
                json!({"alias":alias,"incarnation":row.incarnation}),
                None,
            )
            .await?;
    }
    tx.commit().await.map_err(|_| Error::database())?;
    Ok(LiteLlmDeploymentData {
        model_name: alias.into(),
        model_info: LiteLlmDeploymentIdData { id: id.into() },
        litellm_params: LiteLlmUpstreamModelData { model: raw.into() },
    })
}
