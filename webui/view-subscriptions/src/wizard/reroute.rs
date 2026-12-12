use super::candidates::Prices;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{models, pools};
use bochi_ai_wire_meta::RecordUpdateData;
use bochi_ai_wire_models::ModelDeploymentData;

/// Outcome of a failed reroute; `model_updated` is true when the model moved before the pool step failed.
pub(super) struct RerouteError {
    pub error: ApiError,
    pub model_updated: bool,
}

/// Points an existing model at the pool. With `fallback`, the pool then takes the model's old
/// provider as its metered fallback, and the model carries `prices` if it had none, so the
/// gateway can bill what the fallback serves. The model is written first: a refused model
/// leaves the pool as it was.
pub(super) async fn reroute(
    model: &ModelDeploymentData,
    pool: &str,
    fallback: Option<(&str, Prices)>,
) -> Result<(), RerouteError> {
    let mut data = model.data.clone();
    data.target = format!("pool:{pool}");
    if let Some((_, prices)) = fallback
        && data.input_micros_per_million == 0
        && data.output_micros_per_million == 0
    {
        data.input_micros_per_million = prices.input;
        data.output_micros_per_million = prices.output;
        data.cached_input_micros_per_million = prices.cached;
        data.long_context = prices.long_context;
    }
    let update = RecordUpdateData {
        version: model.version,
        data,
    };
    models::update(&model.id, &update)
        .await
        .map_err(|error| RerouteError {
            error,
            model_updated: false,
        })?;
    let Some((provider, _)) = fallback else {
        return Ok(());
    };
    let after_model = |error| RerouteError {
        error,
        model_updated: true,
    };
    let mut record = pools::get(pool).await.map_err(after_model)?;
    match record.data.fallback.as_deref() {
        Some(current) if current == provider => Ok(()),
        // Another fallback was set since the step loaded; keep it rather than swap it.
        Some(_) => Err(after_model(ApiError::Conflict)),
        None => {
            record.data.fallback = Some(provider.to_owned());
            let update = RecordUpdateData {
                version: record.version,
                data: record.data,
            };
            pools::update(pool, &update)
                .await
                .map(|_| ())
                .map_err(after_model)
        }
    }
}
