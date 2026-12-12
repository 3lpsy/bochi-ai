use bochi_ai_webui_client::{
    ApiError, delete_with_params, get, get_with_params, segment, write_json,
};
use bochi_ai_wire_directory::native::{
    DirectoryPageData, DirectoryPageParams, UserData, UserEditData, UserStoreData,
};
use bochi_ai_wire_meta::{RecordData, RecordDeleteParams, RecordUpdateData};

const PATH: &str = "/api/admin/users";
fn path(id: &str) -> String {
    format!("{PATH}/{}", segment(id))
}
pub async fn list(params: &DirectoryPageParams) -> Result<DirectoryPageData<UserData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn get_one(id: &str) -> Result<RecordData<UserData>, ApiError> {
    get(&path(id)).await
}
pub async fn create(body: &UserStoreData) -> Result<RecordData<UserData>, ApiError> {
    write_json("POST", PATH, body).await
}
pub async fn update(
    id: &str,
    version: i64,
    data: UserEditData,
) -> Result<RecordData<UserData>, ApiError> {
    write_json("PUT", &path(id), &RecordUpdateData { version, data }).await
}
/// Disabling keeps the user and their memberships; they can no longer sign in.
pub async fn disable(id: &str, version: i64) -> Result<(), ApiError> {
    delete_with_params(&path(id), &RecordDeleteParams { version }).await
}
