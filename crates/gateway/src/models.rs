use super::{error::Failure, state::Gateway};
use axum::http::{HeaderMap, StatusCode};
use bochi_ai_access::KeyAccess;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_policy::TeamPolicyConfigData;
pub async fn get_model(g: &Gateway, alias: &str) -> Result<ModelDeploymentConfigData, Failure> {
    let r = g
        .store
        .get("models", alias)
        .await?
        .ok_or(Failure::Reject(StatusCode::NOT_FOUND, "unknown model"))?;
    serde_json::from_value::<ModelDeploymentConfigData>(r.data)
        .ok()
        .filter(|m| m.enabled)
        .ok_or(Failure::Reject(StatusCode::NOT_FOUND, "unknown model"))
}
pub(crate) async fn policy(g: &Gateway, key: &KeyAccess) -> Result<TeamPolicyConfigData, Failure> {
    g.store
        .get("policies", &key.team_id)
        .await?
        .map(|r| {
            serde_json::from_value(r.data).map_err(|_| Failure::invalid("invalid stored policy"))
        })
        .unwrap_or_else(|| Ok(TeamPolicyConfigData::default()))
}
/// Extracts the model alias from a Gemini native `/v1beta/models/{model}:{action}` path.
pub(crate) fn path_alias(path: &str) -> Option<&str> {
    path.strip_prefix("/v1beta/models/")
        .and_then(|p| p.rsplit_once(':'))
        .map(|(m, _)| m)
}

/// Validates and extracts a model alias known from forced routing, headers, or path before reading the body.
pub(crate) fn early_alias(
    forced: Option<&str>,
    headers: &HeaderMap,
    path: &str,
) -> Result<Option<String>, Failure> {
    let native = path_alias(path);
    let header = headers.get("x-bochi-model").and_then(|v| v.to_str().ok());
    let Some(alias) = forced.or(native).or(header) else {
        return Ok(None);
    };
    if !bochi_ai_wire_meta::is_valid_id(alias)
        || [native, header].into_iter().flatten().any(|v| v != alias)
    {
        return Err(Failure::invalid("conflicting or invalid model aliases"));
    }
    Ok(Some(alias.to_owned()))
}

pub(crate) fn select_alias(
    forced: Option<String>,
    payload: &super::body::Payload,
    headers: &HeaderMap,
    path: &str,
    key: &KeyAccess,
) -> Result<String, Failure> {
    let native = path_alias(path);
    let header = headers.get("x-bochi-model").and_then(|v| v.to_str().ok());
    let alias = forced
        .as_deref()
        .or(payload.model())
        .or(native)
        .or(header)
        .or_else(|| (key.allowed_models.len() == 1).then(|| key.allowed_models[0].as_str()))
        .ok_or(Failure::invalid("supply a model or x-bochi-model"))?;
    if !bochi_ai_wire_meta::is_valid_id(alias)
        || [payload.model(), native, header]
            .into_iter()
            .flatten()
            .any(|v| v != alias)
    {
        return Err(Failure::invalid("conflicting or invalid model aliases"));
    }
    Ok(alias.to_owned())
}

#[cfg(test)]
mod tests {
    use super::path_alias;

    #[test]
    fn gemini_path_alias_preserves_colons_in_model_tags() {
        assert_eq!(
            path_alias("/v1beta/models/gemma3:27b:streamGenerateContent"),
            Some("gemma3:27b")
        );
        assert_eq!(
            path_alias("/v1beta/models/gemini-2.5-pro:generateContent"),
            Some("gemini-2.5-pro")
        );
    }
}
