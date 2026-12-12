use bochi_ai_webui_client::{
    ApiError, delete_with_params, get, get_with_params, segment, write_json,
};
use bochi_ai_wire_meta::{RecordDeleteParams, RecordListParams};
use bochi_ai_wire_policy::{TeamPolicyData, TeamPolicyStoreData, TeamPolicyUpdateData};

const PATH: &str = "/api/admin/records/policies";
fn path(id: &str) -> String {
    format!("{PATH}/{}", segment(id))
}

pub async fn list(params: &RecordListParams) -> Result<Vec<TeamPolicyData>, ApiError> {
    get_with_params(PATH, params).await
}
/// Every policy, for the list page and the team picker that skips teams which have one.
pub async fn all() -> Result<Vec<TeamPolicyData>, ApiError> {
    crate::records::choices(PATH).await
}
pub async fn get_one(id: &str) -> Result<TeamPolicyData, ApiError> {
    get(&path(id)).await
}
pub async fn create(input: &TeamPolicyStoreData) -> Result<TeamPolicyData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
pub async fn update(id: &str, input: &TeamPolicyUpdateData) -> Result<TeamPolicyData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &path(id), input).await
}
pub async fn remove(id: &str, version: i64) -> Result<(), ApiError> {
    delete_with_params(&path(id), &RecordDeleteParams { version }).await
}
