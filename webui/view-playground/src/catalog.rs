use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{lookups, models::choices as deployments};
use bochi_ai_webui_kit_form::Choice;
use bochi_ai_wire_keys::KeyStatus;

/// What the model card shows about one enabled model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModelFacts {
    pub id: String,
    pub upstream: String,
    pub context: u32,
    pub max_output: u32,
    pub input_micros: i64,
    pub output_micros: i64,
    /// A subscription pool serves it, so the plan covers the price.
    pub covered: bool,
}

pub(crate) async fn models() -> Result<Vec<ModelFacts>, ApiError> {
    Ok(deployments()
        .await?
        .into_iter()
        .filter(|row| row.data.enabled)
        .map(|row| ModelFacts {
            upstream: row.data.upstream_model,
            context: row.data.max_input_tokens,
            max_output: row.data.max_output_tokens,
            input_micros: row.data.input_micros_per_million,
            output_micros: row.data.output_micros_per_million,
            covered: row.data.target.starts_with("pool:"),
            id: row.id,
        })
        .collect())
}

/// Active keys by alias. The playground sends as one of them so grants and limits apply.
pub(crate) async fn active_keys() -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::all_keys(Some(KeyStatus::Active))
        .await?
        .into_iter()
        .map(|row| {
            Choice::new(row.data.key.key_id.clone(), row.data.key.key_alias)
                .hint(row.data.key.key_id)
        })
        .collect())
}
