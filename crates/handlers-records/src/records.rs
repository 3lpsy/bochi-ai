use axum::{
    Json,
    extract::{Path, Query, State},
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{
    RecordData, RecordDeleteParams, RecordListParams, RecordStoreData, RecordUpdateData,
    is_catalog_id, is_reserved_id, is_valid_id,
};
use bochi_ai_wire_policy::{GatewaySettingsConfigData, TeamPolicyConfigData};
use bochi_ai_wire_subscriptions::PoolMovesData;
use serde::de::DeserializeOwned;
use serde_json::Value;
use validator::Validate;

fn collection(kind: &str, write: bool) -> Result<(), Error> {
    match kind {
        "providers" | "subscriptions" | "pools" | "models" | "policies" | "settings" => Ok(()),
        "requests" | "keys" | "teams" | "users" | "budgets" | "budget_alerts" | "oidc"
            if !write =>
        {
            Ok(())
        }
        _ => Err(Error::missing()),
    }
}
fn decode<T: DeserializeOwned + Validate>(v: &Value) -> Result<T, Error> {
    let data: T = serde_json::from_value(v.clone()).map_err(|_| Error::bad("invalid fields"))?;
    data.validate()
        .map_err(|_| Error::bad("field outside allowed range"))?;
    Ok(data)
}
pub(crate) async fn write(
    s: &RecordStore,
    kind: &str,
    id: &str,
    data: Value,
    expected: Option<i64>,
) -> Result<RecordData, Error> {
    write_moving(s, kind, id, data, expected)
        .await
        .map(|(row, _)| row)
}

/// Writes a record; an account whose plan changed leaves and joins pools in the same transaction.
pub(crate) async fn write_moving(
    s: &RecordStore,
    kind: &str,
    id: &str,
    data: Value,
    expected: Option<i64>,
) -> Result<(RecordData, PoolMovesData), Error> {
    collection(kind, true)?;
    let valid_id = match kind {
        "providers" | "subscriptions" | "pools" => is_catalog_id(id),
        _ => is_valid_id(id),
    };
    if !valid_id {
        return Err(Error::bad("invalid record identifier"));
    }
    if expected.is_none() && is_reserved_id(id) {
        return Err(Error::bad("\"new\" is reserved; choose another identifier"));
    }
    let tx = s.begin_write().await?;
    match kind {
        "providers" | "subscriptions" | "pools" => {
            bochi_ai_subscriptions::validate_links_for_in(s, &tx, kind, Some(id), &data)
                .await
                .map_err(link_error)?;
        }
        "policies" => {
            decode::<TeamPolicyConfigData>(&data)?;
            if s.get_in(&tx, "teams", id).await?.is_none() {
                return Err(Error::bad("select an existing team"));
            }
        }
        "settings" => {
            if id != "gateway" {
                return Err(Error::bad("unknown settings document"));
            }
            let settings = decode::<GatewaySettingsConfigData>(&data)?;
            let row = s.put_in(&tx, kind, id, data, expected).await?;
            tx.commit().await.map_err(|_| Error::database())?;
            bochi_ai_request_logs::tighten(
                s,
                None,
                settings.full_request_archive_days,
                settings.full_request_prune_days,
            )
            .await?;
            return Ok((row, PoolMovesData::default()));
        }
        "models" => {
            let model = serde_json::from_value(data).map_err(|_| Error::bad("invalid fields"))?;
            let row = crate::write_model_in(s, &tx, id, model, expected).await?;
            tx.commit().await.map_err(|_| Error::database())?;
            return Ok((row, PoolMovesData::default()));
        }
        _ => return Err(Error::missing()),
    }
    let previous = if expected.is_some() && matches!(kind, "providers" | "subscriptions") {
        s.get_in(&tx, kind, id).await?
    } else {
        None
    };
    let row = s.put_in(&tx, kind, id, data, expected).await?;
    let mut moves = PoolMovesData::default();
    if let Some(previous) = previous {
        bochi_ai_subscriptions::retire_rebound_credentials(s, &tx, kind, &previous, &row.data)
            .await
            .map_err(|_| Error::database())?;
        if kind == "subscriptions" {
            moves = bochi_ai_subscriptions::follow_plan_change(s, &tx, &previous, &row.data)
                .await
                .map_err(link_error)?;
        }
    }
    tx.commit().await.map_err(|_| Error::database())?;
    Ok((row, moves))
}
pub(crate) fn list_bounds(
    params: RecordListParams,
    default_limit: u64,
) -> Result<(u64, u64, Option<String>), Error> {
    params.bounds(default_limit).map_err(|errors| {
        if errors.field_errors().contains_key("limit") {
            Error::bad("limit must be 1 through 1000")
        } else {
            Error::bad("search must contain 1 through 128 bytes without control characters")
        }
    })
}

pub async fn list(
    State(s): State<RecordStore>,
    Path(kind): Path<String>,
    Query(p): Query<RecordListParams>,
) -> Result<Json<Vec<RecordData>>, Error> {
    collection(&kind, false)?;
    let (limit, offset, search) = list_bounds(p, if kind == "requests" { 100 } else { 1000 })?;
    Ok(Json(
        bochi_ai_queries::page(s.db(), &kind, limit, offset, search.as_deref())
            .await
            .map_err(|_| Error::database())?,
    ))
}
pub async fn get(
    State(s): State<RecordStore>,
    Path((kind, id)): Path<(String, String)>,
) -> Result<Json<RecordData>, Error> {
    collection(&kind, false)?;
    Ok(Json(s.get(&kind, &id).await?.ok_or_else(Error::missing)?))
}
// Read-only collections retain the existing rejection for malformed mutation envelopes.
pub async fn reject_create(_: Json<RecordStoreData>) -> Error {
    Error::missing()
}
pub async fn reject_update(_: Json<RecordUpdateData>) -> Error {
    Error::missing()
}
pub async fn reject_remove(_: Query<RecordDeleteParams>) -> Error {
    Error::missing()
}

// The link checks' messages name what is wrong; storage failures stay generic.
fn link_error(error: bochi_ai_subscriptions::SubscriptionError) -> Error {
    use bochi_ai_subscriptions::SubscriptionError as E;
    match error {
        E::Invalid(message) => Error::bad(message),
        E::MemberMismatch(_) => Error(
            axum::http::StatusCode::BAD_REQUEST,
            error.to_string().into(),
            Vec::new(),
        ),
        E::Missing => Error::bad("a linked provider or account does not exist"),
        E::Storage => Error::database(),
        _ => Error::bad("invalid provider, subscription or pool configuration"),
    }
}
