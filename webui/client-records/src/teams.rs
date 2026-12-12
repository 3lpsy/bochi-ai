use bochi_ai_webui_client::{
    ApiError, delete_with_params, get, get_with_params, segment, write_json,
};
use bochi_ai_wire_directory::native::{
    DirectoryPageData, DirectoryPageParams, TeamData, TeamEditData, TeamRowData, TeamStoreData,
};
use bochi_ai_wire_meta::{RecordData, RecordDeleteParams, RecordUpdateData};

const PATH: &str = "/api/admin/teams";
fn path(id: &str) -> String {
    format!("{PATH}/{}", segment(id))
}
/// One page of teams with this month's spend.
pub async fn list(
    params: &DirectoryPageParams,
) -> Result<DirectoryPageData<TeamRowData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn get_one(id: &str) -> Result<RecordData<TeamRowData>, ApiError> {
    get(&path(id)).await
}
/// Writes return the stored record, without the spend summary that reads add.
pub async fn create(body: &TeamStoreData) -> Result<RecordData<TeamData>, ApiError> {
    write_json("POST", PATH, body).await
}
pub async fn update(
    id: &str,
    version: i64,
    data: TeamEditData,
) -> Result<RecordData<TeamData>, ApiError> {
    write_json("PUT", &path(id), &RecordUpdateData { version, data }).await
}
/// Archiving keeps the team and its history; its keys stop working.
pub async fn archive(id: &str, version: i64) -> Result<(), ApiError> {
    delete_with_params(&path(id), &RecordDeleteParams { version }).await
}
