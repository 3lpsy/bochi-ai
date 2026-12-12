use axum::{
    Json,
    extract::{Query, State},
};
use bochi_ai_access::{Access, AccessError, decode_record, validate_id};
use bochi_ai_queries::{DirectoryFilter, DirectoryKind, directory, last_used};
use bochi_ai_wire_directory::native::DirectoryPageData;
use bochi_ai_wire_keys::native::{VirtualKeyData, VirtualKeyListParams, VirtualKeyRowData};
use bochi_ai_wire_meta::RecordData;
use chrono::Utc;
use std::collections::HashMap;

/// The admin key table: one page of keys with status, spend, effective cap and last use.
pub async fn list(
    State(access): State<Access>,
    Query(params): Query<VirtualKeyListParams>,
) -> Result<Json<DirectoryPageData<VirtualKeyRowData>>, AccessError> {
    if !params.is_valid() {
        return Err(AccessError::Invalid("key list parameters"));
    }
    for id in [&params.team_id, &params.budget_id, &params.user_id]
        .into_iter()
        .flatten()
    {
        validate_id(id)?;
    }
    let now = Utc::now().to_rfc3339();
    let page = directory(
        access.store().db(),
        DirectoryKind::Keys,
        DirectoryFilter {
            team_id: params.team_id.as_deref(),
            budget_id: params.budget_id.as_deref(),
            user_id: params.user_id.as_deref(),
            search: Some(params.search.trim()),
            key_status: params.status.map(|status| (status, now.as_str())),
            ..Default::default()
        },
        params.page,
        params.page_size,
    )
    .await?;
    let keys = page
        .records
        .into_iter()
        .map(|row| {
            let key: bochi_ai_wire_keys::VirtualKeyData =
                decode_record(row.data).map_err(|_| AccessError::Storage)?;
            Ok((
                row.id,
                row.incarnation,
                row.version,
                VirtualKeyData::from(key),
            ))
        })
        .collect::<Result<Vec<_>, AccessError>>()?;
    let ids: Vec<&str> = keys.iter().map(|(id, ..)| id.as_str()).collect();
    let spend = access.ledger().spent_many("key", &ids).await?;
    let used = last_used(access.store().db(), &ids).await?;
    let caps = budget_caps(
        &access,
        keys.iter().filter_map(|k| k.3.budget_id.as_deref()),
    )
    .await?;
    let items = keys
        .into_iter()
        .map(|(id, incarnation, version, key)| {
            let policy_cap = key.budget_id.as_ref().and_then(|b| caps.get(b).copied());
            let budget_limit_micros = [key.max_budget_micros, policy_cap]
                .into_iter()
                .flatten()
                .min();
            RecordData {
                data: VirtualKeyRowData {
                    spend_micros: spend.get(&id).copied().unwrap_or(0),
                    last_used_at: used.get(&id).copied(),
                    budget_limit_micros,
                    key,
                },
                id,
                incarnation,
                version,
            }
        })
        .collect();
    Ok(Json(DirectoryPageData {
        items,
        page: params.page,
        page_size: params.page_size,
        total: page.total,
    }))
}

// Hard caps of the referenced budget policies, in micro-USD.
async fn budget_caps(
    access: &Access,
    ids: impl Iterator<Item = &str>,
) -> Result<HashMap<String, i64>, AccessError> {
    let mut ids: Vec<&str> = ids.collect();
    ids.sort_unstable();
    ids.dedup();
    let rows = access
        .store()
        .get_many_in(access.store().db(), "budgets", &ids)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let usd = row.data["max_budget"].as_f64()?;
            Some((row.id, (usd * 1_000_000.0).round() as i64))
        })
        .collect())
}
