use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::lookups;
use std::collections::BTreeMap;

/// Team ID to name, for list cells, headers and the team picker.
pub(crate) async fn team_names() -> Result<BTreeMap<String, String>, ApiError> {
    Ok(lookups::teams()
        .await?
        .into_iter()
        .map(|team| (team.id, team.data.name))
        .collect())
}
