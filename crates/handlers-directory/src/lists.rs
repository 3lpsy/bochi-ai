use crate::Directory;
use axum::{
    Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use bochi_ai_access::AccessError;
use bochi_ai_handlers_shared::StoredDocument;
use bochi_ai_queries::{DirectoryFilter, DirectoryPage};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{BudgetData, DirectoryListParams, TeamData, UserData, UserListData};
use bochi_ai_wire_keys::{VirtualKeyData, VirtualKeyListData};
use bochi_ai_wire_meta::RecordData;
use serde::de::DeserializeOwned;

async fn page(
    store: &RecordStore,
    kind: Directory,
    q: &DirectoryListParams,
) -> Result<(DirectoryPage, usize, u64), AccessError> {
    let (page, limit) = q
        .page
        .bounds()
        .map_err(|_| AccessError::Invalid("pagination"))?;
    let filter = DirectoryFilter {
        team_id: q.team_id.as_deref(),
        user_id: q.user_id.as_deref(),
        key_alias: q.key_alias.as_deref(),
        ..Default::default()
    };
    let result = bochi_ai_queries::directory(store.db(), kind, filter, page, limit).await?;
    let pages = result.total.div_ceil(limit as u64);
    Ok((result, page, pages))
}
fn documents<T: DeserializeOwned>(
    rows: Vec<RecordData>,
) -> Result<Vec<StoredDocument<T>>, AccessError> {
    rows.into_iter()
        .map(|row| StoredDocument::checked(row.data).map_err(|_| AccessError::Storage))
        .collect()
}
pub async fn keys(
    State(store): State<RecordStore>,
    Query(q): Query<DirectoryListParams>,
) -> Result<Response, AccessError> {
    let (result, current_page, total_pages) = page(&store, Directory::Keys, &q).await?;
    let total_count = result.total;
    if q.return_full_object == Some(false) {
        let keys = result
            .records
            .iter()
            .map(|row| {
                row.data["id"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or(AccessError::Storage)
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Json(VirtualKeyListData {
            keys,
            total_count,
            total_pages,
            current_page,
        })
        .into_response());
    }
    let keys = documents::<VirtualKeyData>(result.records)?;
    Ok(Json(VirtualKeyListData {
        keys,
        total_count,
        total_pages,
        current_page,
    })
    .into_response())
}
pub async fn users(
    State(store): State<RecordStore>,
    Query(q): Query<DirectoryListParams>,
) -> Result<Json<UserListData<StoredDocument<UserData>>>, AccessError> {
    let (result, page, total_pages) = page(&store, Directory::Users, &q).await?;
    Ok(Json(UserListData {
        users: documents(result.records)?,
        total: result.total,
        total_pages,
        page,
    }))
}
pub async fn teams(
    State(store): State<RecordStore>,
    Query(q): Query<DirectoryListParams>,
) -> Result<Json<Vec<StoredDocument<TeamData>>>, AccessError> {
    let (result, _, _) = page(&store, Directory::Teams, &q).await?;
    Ok(Json(documents(result.records)?))
}
pub async fn budgets(
    State(store): State<RecordStore>,
    Query(q): Query<DirectoryListParams>,
) -> Result<Json<Vec<StoredDocument<BudgetData>>>, AccessError> {
    let (result, _, _) = page(&store, Directory::Budgets, &q).await?;
    Ok(Json(documents(result.records)?))
}
