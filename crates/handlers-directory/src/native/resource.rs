use crate::Directory;
use bochi_ai_access::{AccessError, decode_record};
use bochi_ai_wire_directory::{
    self as stored,
    native::{
        BudgetData, BudgetEditData, BudgetPeriod, TeamData, TeamEditData, UserData, UserEditData,
    },
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

pub trait DirectoryResource: Serialize + DeserializeOwned + Send + Sync + 'static {
    const RESOURCE: Directory;
    fn read(data: Value) -> Result<Self, AccessError>;
}
pub trait EditableDirectory: DirectoryResource {
    type Store: Serialize + DeserializeOwned + Send;
    type Edit: Serialize + DeserializeOwned + Send;
    /// Native field names that differ from the stored, LiteLLM-compatible ones.
    const STORED_NAMES: &'static [(&'static str, &'static str)];
}

fn micros(amount: Option<f64>) -> Result<Option<i64>, AccessError> {
    amount
        .map(|usd| {
            if !(0.0..=1_000_000_000.0).contains(&usd) {
                return Err(AccessError::Storage);
            }
            Ok((usd * 1_000_000.).round() as i64)
        })
        .transpose()
}

impl DirectoryResource for TeamData {
    const RESOURCE: Directory = Directory::Teams;
    fn read(data: Value) -> Result<Self, AccessError> {
        let row: stored::TeamData = decode_record(data).map_err(|_| AccessError::Storage)?;
        Ok(Self {
            name: row.team_alias,
            models: row.models,
            max_budget_micros: micros(row.max_budget)?,
            budget_id: row.budget_id,
            blocked: row.blocked,
            members: row.members_with_roles,
        })
    }
}
impl EditableDirectory for TeamData {
    type Store = bochi_ai_wire_directory::native::TeamStoreFields;
    type Edit = TeamEditData;
    const STORED_NAMES: &'static [(&'static str, &'static str)] = &[("name", "team_alias")];
}
impl DirectoryResource for UserData {
    const RESOURCE: Directory = Directory::Users;
    fn read(data: Value) -> Result<Self, AccessError> {
        let row: stored::UserData = decode_record(data).map_err(|_| AccessError::Storage)?;
        Ok(Self {
            role: row.user_role,
            team_id: row.team_id,
            disabled: row.disabled,
            email: row.user_email,
            name: row.user_alias,
            last_sign_in_at: row
                .last_sign_in_at
                .and_then(|at| chrono::DateTime::parse_from_rfc3339(&at).ok())
                .map(|at| at.to_utc()),
        })
    }
}
impl EditableDirectory for UserData {
    type Store = UserEditData;
    type Edit = UserEditData;
    const STORED_NAMES: &'static [(&'static str, &'static str)] = &[
        ("role", "user_role"),
        ("email", "user_email"),
        ("name", "user_alias"),
    ];
}
impl DirectoryResource for BudgetData {
    const RESOURCE: Directory = Directory::Budgets;
    fn read(data: Value) -> Result<Self, AccessError> {
        let row: stored::BudgetData = decode_record(data).map_err(|_| AccessError::Storage)?;
        Ok(Self {
            name: row.budget_alias,
            period: BudgetPeriod::Monthly,
            max_budget_micros: micros(row.max_budget)?,
            soft_budget_micros: micros(row.soft_budget)?,
            archived: row.archived,
        })
    }
}
impl EditableDirectory for BudgetData {
    type Store = BudgetEditData;
    type Edit = BudgetEditData;
    const STORED_NAMES: &'static [(&'static str, &'static str)] = &[("name", "budget_alias")];
}

pub(super) fn stored_fields<T: EditableDirectory>(
    edit: impl Serialize,
) -> Result<Map<String, Value>, AccessError> {
    let Value::Object(fields) =
        serde_json::to_value(edit).map_err(|_| AccessError::Invalid("fields"))?
    else {
        return Err(AccessError::Invalid("fields"));
    };
    let mut stored = Map::new();
    for (key, value) in fields {
        let (name, value) = match key.as_str() {
            "max_budget_micros" | "soft_budget_micros" => {
                let dollars = if value.is_null() {
                    Value::Null
                } else {
                    let micros = value
                        .as_i64()
                        .filter(|n| (0..=1_000_000_000_000_000).contains(n))
                        .ok_or(AccessError::Invalid("budget amount"))?;
                    serde_json::json!(micros as f64 / 1_000_000.)
                };
                (key.trim_end_matches("_micros"), dollars)
            }
            other => (
                T::STORED_NAMES
                    .iter()
                    .find(|(native, _)| *native == other)
                    .map_or(other, |(_, stored)| stored),
                value,
            ),
        };
        stored.insert(name.to_owned(), value);
    }
    Ok(stored)
}
