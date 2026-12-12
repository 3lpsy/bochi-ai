use super::rows::{page, record};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use bochi_ai_access::{Access, AccessError};
use bochi_ai_queries::{DirectoryKind as Kind, budget_scopes};
use bochi_ai_wire_directory::native::{
    BudgetData, BudgetRowData, DirectoryPageData, DirectoryPageParams, TeamData, TeamRowData,
};
use bochi_ai_wire_meta::RecordData;
use std::collections::HashMap;

/// `GET /api/admin/teams`: teams with this month's spend.
pub async fn teams(
    State(access): State<Access>,
    Query(params): Query<DirectoryPageParams>,
) -> Result<Json<DirectoryPageData<TeamRowData>>, AccessError> {
    let page = page::<TeamData>(access.store(), &params).await?;
    let ids: Vec<&str> = page.items.iter().map(|row| row.id.as_str()).collect();
    let spend = access.ledger().spent_many("team", &ids).await?;
    Ok(Json(map_page(page, |id, team| TeamRowData {
        spend_micros: spend.get(id).copied().unwrap_or(0),
        team,
    })))
}
pub async fn team(
    State(access): State<Access>,
    Path(id): Path<String>,
) -> Result<Json<RecordData<TeamRowData>>, AccessError> {
    let row = record::<TeamData>(access.store(), &id).await?;
    let spend_micros = access.ledger().spent("team", &row.id).await?;
    Ok(Json(map_record(row, |_, team| TeamRowData {
        team,
        spend_micros,
    })))
}

/// `GET /api/admin/budgets`: budgets with what they cap and the closest any of it is to the cap.
pub async fn budgets(
    State(access): State<Access>,
    Query(params): Query<DirectoryPageParams>,
) -> Result<Json<DirectoryPageData<BudgetRowData>>, AccessError> {
    let page = page::<BudgetData>(access.store(), &params).await?;
    let ids: Vec<&str> = page.items.iter().map(|row| row.id.as_str()).collect();
    let usage = usage(&access, &ids).await?;
    Ok(Json(map_page(page, |id, budget| {
        row(budget, usage.get(id))
    })))
}
pub async fn budget(
    State(access): State<Access>,
    Path(id): Path<String>,
) -> Result<Json<RecordData<BudgetRowData>>, AccessError> {
    let found = record::<BudgetData>(access.store(), &id).await?;
    let usage = usage(&access, &[found.id.as_str()]).await?;
    let use_of = usage.get(&found.id).cloned();
    Ok(Json(map_record(found, |_, budget| {
        row(budget, use_of.as_ref())
    })))
}

#[derive(Clone, Default)]
struct Usage {
    keys: u64,
    teams: u64,
    top: i64,
}

fn row(budget: BudgetData, usage: Option<&Usage>) -> BudgetRowData {
    let usage = usage.cloned().unwrap_or_default();
    BudgetRowData {
        budget,
        keys: usage.keys,
        teams: usage.teams,
        top_spend_micros: usage.top,
    }
}

async fn usage(access: &Access, ids: &[&str]) -> Result<HashMap<String, Usage>, AccessError> {
    let scopes = budget_scopes(access.store().db(), ids).await?;
    let of = |kind| {
        scopes
            .iter()
            .filter(move |s| s.kind == kind)
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
    };
    let keys = access.ledger().spent_many("key", &of(Kind::Keys)).await?;
    let teams = access.ledger().spent_many("team", &of(Kind::Teams)).await?;
    let mut usage: HashMap<String, Usage> = HashMap::new();
    for scope in &scopes {
        let entry = usage.entry(scope.budget_id.clone()).or_default();
        let spent = if scope.kind == Kind::Keys {
            entry.keys += 1;
            keys.get(&scope.id)
        } else {
            entry.teams += 1;
            teams.get(&scope.id)
        };
        entry.top = entry.top.max(spent.copied().unwrap_or(0));
    }
    Ok(usage)
}

fn map_record<T, U>(row: RecordData<T>, f: impl FnOnce(&str, T) -> U) -> RecordData<U> {
    let data = f(&row.id, row.data);
    RecordData {
        id: row.id,
        incarnation: row.incarnation,
        version: row.version,
        data,
    }
}
fn map_page<T, U>(
    page: DirectoryPageData<T>,
    mut f: impl FnMut(&str, T) -> U,
) -> DirectoryPageData<U> {
    DirectoryPageData {
        items: page
            .items
            .into_iter()
            .map(|row| map_record(row, &mut f))
            .collect(),
        page: page.page,
        page_size: page.page_size,
        total: page.total,
    }
}
