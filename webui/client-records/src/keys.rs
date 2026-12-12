use bochi_ai_webui_client::{
    ApiError, delete_json_with_params, get, get_with_params, segment, write_json,
};
use bochi_ai_wire_directory::native::{DirectoryPageData, DirectoryPageParams};
use bochi_ai_wire_keys::native::{
    VirtualKeyData, VirtualKeyEditFields, VirtualKeyInfoData, VirtualKeyIssuedData,
    VirtualKeyListParams, VirtualKeyRevisionData, VirtualKeyRotateData, VirtualKeyRowData,
    VirtualKeyStoreData, VirtualKeyUpdateData,
};
use bochi_ai_wire_meta::RecordDeleteParams;

const PATH: &str = "/api/admin/keys";
fn path(id: &str) -> String {
    format!("{PATH}/{}", segment(id))
}
/// One page of keys with the total, for the list's pager.
pub async fn page(
    params: &DirectoryPageParams,
) -> Result<DirectoryPageData<VirtualKeyData>, ApiError> {
    get_with_params(PATH, params).await
}
/// One page of the key table, filtered by team and status.
pub async fn list(
    params: &VirtualKeyListParams,
) -> Result<DirectoryPageData<VirtualKeyRowData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn issue(body: &VirtualKeyStoreData) -> Result<VirtualKeyIssuedData, ApiError> {
    write_json("POST", PATH, body).await
}
pub async fn info(id: &str) -> Result<VirtualKeyInfoData, ApiError> {
    get(&path(id)).await
}
pub async fn update(
    id: &str,
    version: i64,
    data: VirtualKeyEditFields,
) -> Result<VirtualKeyRevisionData, ApiError> {
    write_json("PUT", &path(id), &VirtualKeyUpdateData { version, data }).await
}
pub async fn rotate(id: &str, version: i64) -> Result<VirtualKeyIssuedData, ApiError> {
    write_json(
        "POST",
        &format!("{}/rotate", path(id)),
        &VirtualKeyRotateData { version },
    )
    .await
}
pub async fn revoke(id: &str, version: i64) -> Result<VirtualKeyRevisionData, ApiError> {
    delete_json_with_params(&path(id), &RecordDeleteParams { version }).await
}
