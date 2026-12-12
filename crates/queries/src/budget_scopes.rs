use crate::{directory::DirectoryKind, fields::field};
use bochi_ai_orm::record;
use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, ExprTrait, QueryFilter};

/// A key or team that a budget policy caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetScope {
    pub kind: DirectoryKind,
    pub id: String,
    pub budget_id: String,
}

/// Unrevoked keys and every team that cite one of `budget_ids`, in one read.
pub async fn budget_scopes(
    db: &DatabaseConnection,
    budget_ids: &[&str],
) -> Result<Vec<BudgetScope>, DbErr> {
    if budget_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = record::Entity::find()
        .filter(record::Column::Kind.is_in(["keys", "teams"]))
        .filter(field("$.budget_id").is_in(budget_ids.iter().copied()))
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let kind = match row.kind.as_str() {
                "keys" if row.data["revoked"] != true => DirectoryKind::Keys,
                "teams" => DirectoryKind::Teams,
                _ => return None,
            };
            Some(BudgetScope {
                kind,
                budget_id: row.data["budget_id"].as_str()?.to_owned(),
                id: row.id,
            })
        })
        .collect())
}
