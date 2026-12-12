use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_access::{AccessError, validate_id};
use bochi_ai_handlers_shared::StoredDocument;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{
    BudgetData, BudgetInfoRequestData, TeamData, TeamInfoData, TeamInfoParams, UserData,
    UserInfoData, UserInfoParams,
};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::Value;

async fn lookup(
    store: &RecordStore,
    kind: &str,
    id: Option<String>,
) -> Result<(String, Value), AccessError> {
    let key = id.ok_or(AccessError::Invalid("identifier"))?;
    validate_id(&key)?;
    let data = store
        .get(kind, &key)
        .await?
        .ok_or(AccessError::Missing)?
        .data;
    Ok((key, data))
}
pub async fn team_info(
    State(store): State<RecordStore>,
    Query(params): Query<TeamInfoParams>,
) -> Result<Json<TeamInfoData<StoredDocument<TeamData>>>, AccessError> {
    let (team_id, team_info) = lookup(&store, "teams", params.team_id).await?;
    Ok(Json(TeamInfoData {
        team_id,
        team_info: StoredDocument::checked(team_info).map_err(|_| AccessError::Storage)?,
    }))
}
pub async fn user_info(
    State(store): State<RecordStore>,
    Query(params): Query<UserInfoParams>,
) -> Result<Json<UserInfoData<StoredDocument<UserData>>>, AccessError> {
    let (user_id, user_info) = lookup(&store, "users", params.user_id).await?;
    Ok(Json(UserInfoData {
        user_id,
        user_info: StoredDocument::checked(user_info).map_err(|_| AccessError::Storage)?,
    }))
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum BudgetLookup {
    Request(BudgetInfoRequestData<Value>),
    Invalid(IgnoredAny),
}
pub async fn budget_info(
    State(store): State<RecordStore>,
    Json(q): Json<BudgetLookup>,
) -> Result<Json<Vec<StoredDocument<BudgetData>>>, AccessError> {
    let entries = match q {
        BudgetLookup::Request(BudgetInfoRequestData::Many { budgets }) => budgets,
        BudgetLookup::Request(BudgetInfoRequestData::One { budget_id }) => vec![budget_id],
        BudgetLookup::Invalid(_) => return Err(AccessError::Invalid("budget")),
    };
    if entries.is_empty() || entries.len() > 100 {
        return Err(AccessError::Invalid("budgets"));
    }
    let mut result = vec![];
    for entry in entries {
        let key = entry.as_str().ok_or(AccessError::Invalid("budget"))?;
        validate_id(key)?;
        let row = store
            .get("budgets", key)
            .await?
            .ok_or(AccessError::Missing)?
            .data;
        result.push(StoredDocument::checked(row).map_err(|_| AccessError::Storage)?);
    }
    Ok(Json(result))
}
