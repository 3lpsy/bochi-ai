use bochi_ai_webui_client::{ApiError, get_with_params};
use bochi_ai_wire_directory::native::{
    BudgetData, DirectoryPageData, DirectoryPageParams, TeamData, UserData,
};
use bochi_ai_wire_keys::{
    KeyStatus,
    native::{VirtualKeyListParams, VirtualKeyRowData},
};
use bochi_ai_wire_meta::{RecordData, ResponsableData};

const PAGE: usize = 100;
// Pickers list every record; this bounds the walk if a directory grows past what a picker can show.
const MAX_PAGES: usize = 20;

async fn all<T: ResponsableData>(path: &str) -> Result<Vec<RecordData<T>>, ApiError> {
    let mut items = Vec::new();
    for page in 1..=MAX_PAGES {
        let params = DirectoryPageParams {
            page,
            page_size: PAGE,
            ..Default::default()
        };
        let response: DirectoryPageData<T> = get_with_params(path, &params).await?;
        let done = (page * PAGE) as u64 >= response.total || response.items.is_empty();
        items.extend(response.items);
        if done {
            break;
        }
    }
    Ok(items)
}

pub async fn teams() -> Result<Vec<RecordData<TeamData>>, ApiError> {
    all("/api/admin/teams").await
}
pub async fn users() -> Result<Vec<RecordData<UserData>>, ApiError> {
    all("/api/admin/users").await
}
pub async fn budgets() -> Result<Vec<RecordData<BudgetData>>, ApiError> {
    all("/api/admin/budgets").await
}

/// Paginates virtual keys past 100 entries for pickers and name maps, optionally filtered by status.
pub async fn all_keys(
    status: Option<KeyStatus>,
) -> Result<Vec<RecordData<VirtualKeyRowData>>, ApiError> {
    let mut items = Vec::new();
    for page in 1..=MAX_PAGES {
        let params = VirtualKeyListParams {
            page,
            page_size: PAGE,
            status,
            ..Default::default()
        };
        let response = crate::keys::list(&params).await?;
        let done = (page * PAGE) as u64 >= response.total || response.items.is_empty();
        items.extend(response.items);
        if done {
            break;
        }
    }
    Ok(items)
}
