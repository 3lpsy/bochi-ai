use super::DirectoryBody;
use crate::Directory;
use axum::{Json, extract::State};
use bochi_ai_access::{AccessError, validate_id};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{
    BudgetDeleteData, DirectoryDeleteResultData, TeamDeleteData, UserDeleteData,
};
use bochi_ai_wire_meta::RecordData;
use sea_orm::DatabaseTransaction;
use serde::de::DeserializeOwned;
use serde_json::json;

pub trait DirectoryDelete: DeserializeOwned + Send + 'static {
    const RESOURCE: Directory;
    fn into_ids(self) -> Vec<String>;
}
impl DirectoryDelete for TeamDeleteData {
    const RESOURCE: Directory = Directory::Teams;
    fn into_ids(self) -> Vec<String> {
        match self {
            Self::Many { team_ids } => team_ids,
            Self::One { team_id } => vec![team_id],
        }
    }
}
impl DirectoryDelete for UserDeleteData {
    const RESOURCE: Directory = Directory::Users;
    fn into_ids(self) -> Vec<String> {
        match self {
            Self::Many { user_ids } => user_ids,
            Self::One { user_id } => vec![user_id],
        }
    }
}
impl DirectoryDelete for BudgetDeleteData {
    const RESOURCE: Directory = Directory::Budgets;
    fn into_ids(self) -> Vec<String> {
        match self {
            Self::Many { budget_ids } => budget_ids,
            Self::One { budget_id } => vec![budget_id],
        }
    }
}

pub async fn remove<T: DirectoryDelete>(
    State(store): State<RecordStore>,
    Json(body): Json<DirectoryBody<T>>,
) -> Result<Json<DirectoryDeleteResultData>, AccessError> {
    let plural = format!("{}s", crate::resource::id_field(T::RESOURCE));
    if body.raw[plural]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| !id.is_string()))
    {
        return Err(AccessError::Invalid("identifier"));
    }
    let ids = body.checked("identifier")?.into_ids();
    if ids.is_empty() || ids.len() > 100 {
        return Err(AccessError::Invalid("batch size"));
    }
    let tx = store.begin_write().await?;
    for id in &ids {
        archive_in(&store, &tx, T::RESOURCE, id, None).await?;
    }
    tx.commit().await?;
    Ok(Json(DirectoryDeleteResultData { deleted: ids }))
}

pub(crate) async fn archive_in(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    resource: Directory,
    id: &str,
    expected: Option<i64>,
) -> Result<RecordData, AccessError> {
    validate_id(id)?;
    let kind = resource.collection();
    let row = store
        .get_in(tx, kind, id)
        .await?
        .ok_or(AccessError::Missing)?;
    if expected.is_some_and(|v| v != row.version) {
        return Err(AccessError::Conflict);
    }
    let state = match resource {
        Directory::Teams => "blocked",
        Directory::Users => "disabled",
        Directory::Budgets => "archived",
        Directory::Keys => return Err(AccessError::Invalid("directory")),
    };
    let mut data = row.data;
    data[state] = json!(true);
    Ok(store.put_in(tx, kind, id, data, Some(row.version)).await?)
}
