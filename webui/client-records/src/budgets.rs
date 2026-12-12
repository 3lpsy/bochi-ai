use bochi_ai_webui_client::{
    ApiError, delete_with_params, get, get_with_params, segment, write_json,
};
use bochi_ai_wire_directory::native::{
    BudgetData, BudgetEditData, BudgetRowData, BudgetStoreData, DirectoryPageData,
    DirectoryPageParams,
};
use bochi_ai_wire_meta::{RecordData, RecordDeleteParams, RecordUpdateData};

const PATH: &str = "/api/admin/budgets";
fn path(id: &str) -> String {
    format!("{PATH}/{}", segment(id))
}
/// One page of budgets with how many keys and teams each caps.
pub async fn list(
    params: &DirectoryPageParams,
) -> Result<DirectoryPageData<BudgetRowData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn get_one(id: &str) -> Result<RecordData<BudgetRowData>, ApiError> {
    get(&path(id)).await
}
/// Writes return the stored record, without the spend summary that reads add.
pub async fn create(body: &BudgetStoreData) -> Result<RecordData<BudgetData>, ApiError> {
    write_json("POST", PATH, body).await
}
pub async fn update(
    id: &str,
    version: i64,
    data: BudgetEditData,
) -> Result<RecordData<BudgetData>, ApiError> {
    write_json("PUT", &path(id), &RecordUpdateData { version, data }).await
}
pub async fn archive(id: &str, version: i64) -> Result<(), ApiError> {
    delete_with_params(&path(id), &RecordDeleteParams { version }).await
}
