use super::DirectoryBody;
use crate::{Directory, Edit};
use axum::{Json, extract::State};
use bochi_ai_access::{AccessError, generate_secret, validate_id, validate_record};
use bochi_ai_handlers_shared::StoredDocument;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{
    BudgetData, BudgetStoreData, BudgetUpdateData, TeamData, TeamStoreData, TeamUpdateData,
    UserData, UserStoreData, UserUpdateData,
};
use bochi_ai_wire_meta::RecordData;
use sea_orm::DatabaseTransaction;
use serde::de::DeserializeOwned;
use serde_json::Map;
use serde_json::{Value, json};

pub trait DirectoryChange: DeserializeOwned + Send + 'static {
    type Output: DeserializeOwned;
    const RESOURCE: Directory;
    const EDIT: Edit;
}
impl DirectoryChange for TeamStoreData {
    type Output = TeamData;
    const RESOURCE: Directory = Directory::Teams;
    const EDIT: Edit = Edit::Create;
}
impl DirectoryChange for TeamUpdateData {
    type Output = TeamData;
    const RESOURCE: Directory = Directory::Teams;
    const EDIT: Edit = Edit::Update;
}
impl DirectoryChange for UserStoreData {
    type Output = UserData;
    const RESOURCE: Directory = Directory::Users;
    const EDIT: Edit = Edit::Create;
}
impl DirectoryChange for UserUpdateData {
    type Output = UserData;
    const RESOURCE: Directory = Directory::Users;
    const EDIT: Edit = Edit::Update;
}
impl DirectoryChange for BudgetStoreData {
    type Output = BudgetData;
    const RESOURCE: Directory = Directory::Budgets;
    const EDIT: Edit = Edit::Create;
}
impl DirectoryChange for BudgetUpdateData {
    type Output = BudgetData;
    const RESOURCE: Directory = Directory::Budgets;
    const EDIT: Edit = Edit::Update;
}

fn defaults(kind: &str, id: &str) -> Value {
    match kind {
        "teams" => {
            json!({"team_id":id,"team_alias":id,"models":["*"],"members_with_roles":[],"blocked":false,"max_budget":null,"budget_id":null})
        }
        "users" => {
            json!({"user_id":id,"user_role":"member","team_id":null,"disabled":false,"user_email":null,"user_alias":null})
        }
        _ => {
            json!({"budget_id":id,"budget_alias":null,"max_budget":null,"soft_budget":null,"archived":false})
        }
    }
}
async fn ensure_links(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    kind: &str,
    data: &Value,
) -> Result<(), AccessError> {
    if kind == "teams"
        && let Some(id) = data["budget_id"].as_str()
    {
        let record = store
            .get_in(tx, "budgets", id)
            .await?
            .ok_or(AccessError::Invalid("budget"))?;
        if record.data["archived"] == true {
            return Err(AccessError::Invalid("archived budget"));
        }
    }
    if kind == "users"
        && let Some(id) = data["team_id"].as_str()
    {
        let team = store
            .get_in(tx, "teams", id)
            .await?
            .ok_or(AccessError::Invalid("team"))?;
        if team.data["blocked"] == true {
            return Err(AccessError::Invalid("archived team"));
        }
    }
    Ok(())
}
pub async fn upsert<T: DirectoryChange>(
    State(store): State<RecordStore>,
    Json(body): Json<DirectoryBody<T>>,
) -> Result<Json<StoredDocument<T::Output>>, AccessError> {
    let resource = T::RESOURCE;
    let field = crate::resource::id_field(resource);
    let create = T::EDIT == Edit::Create;
    let props = body.raw.as_object().ok_or(AccessError::Invalid("record"))?;
    let id = match props.get(field) {
        Some(x) => x
            .as_str()
            .ok_or(AccessError::Invalid("identifier"))?
            .to_owned(),
        None if create => generate_secret()?,
        _ => return Err(AccessError::Invalid("identifier")),
    };
    let mode = if create {
        Save::New
    } else {
        Save::Existing(None)
    };
    let row = save(&store, resource, &id, props, mode, body.typed.is_some()).await?;
    Ok(Json(
        StoredDocument::checked(row.data).map_err(|_| AccessError::Storage)?,
    ))
}

pub(crate) enum Save {
    New,
    Existing(Option<i64>),
}

pub(crate) async fn save(
    store: &RecordStore,
    resource: Directory,
    id: &str,
    props: &Map<String, Value>,
    mode: Save,
    valid_fields: bool,
) -> Result<RecordData, AccessError> {
    validate_id(id)?;
    if matches!(mode, Save::New) && bochi_ai_wire_meta::is_reserved_id(id) {
        return Err(AccessError::Invalid("identifier"));
    }
    let kind = resource.collection();
    let tx = store.begin_write().await?;
    let old = store.get_in(&tx, kind, id).await?;
    match (&mode, &old) {
        (Save::New, Some(_)) => return Err(AccessError::Conflict),
        (Save::Existing(_), None) => return Err(AccessError::Missing),
        (Save::Existing(Some(expected)), Some(row)) if *expected != row.version => {
            return Err(AccessError::Conflict);
        }
        _ => {}
    }
    let version = old.as_ref().map(|r| r.version);
    let old_team = old
        .as_ref()
        .and_then(|r| r.data["team_id"].as_str())
        .map(str::to_owned);
    let known = defaults(kind, id);
    let mut data = old.map(|r| r.data).unwrap_or_else(|| known.clone());
    for (key, value) in props {
        // A record written before a field existed may still set it.
        let is_known = |value: &Value| value.as_object().is_some_and(|map| map.contains_key(key));
        if !is_known(&data) && !is_known(&known) {
            return Err(AccessError::Invalid("record field"));
        }
        if key == bochi_ai_access::LAST_SIGN_IN {
            return Err(AccessError::Invalid("read-only field"));
        }
        if key == "members_with_roles" && value != &data[key] {
            return Err(AccessError::Invalid("use membership operation"));
        }
        data[key] = value.clone();
    }
    if !valid_fields {
        return Err(AccessError::Invalid("record"));
    }
    validate_record(kind, &data)?;
    ensure_links(store, &tx, kind, &data).await?;
    let output = store.put_in(&tx, kind, id, data, version).await?;
    if kind == "users" {
        bochi_ai_access::sync_user_team_in(store, &tx, id, old_team.as_deref(), &output.data)
            .await?;
    }
    tx.commit().await?;
    Ok(output)
}
