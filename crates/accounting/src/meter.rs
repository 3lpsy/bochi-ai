use crate::Error;
use bochi_ai_record_store::RecordStore;
use sea_orm::DatabaseTransaction;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Default, Serialize, Deserialize)]
pub struct Meter {
    pub held: i64,
    pub spent: i64,
}

pub(crate) fn meter_id(kind: &str, scope: &str, month: &str) -> String {
    format!(
        "{}-{}-{}",
        month,
        kind,
        hex::encode(Sha256::digest(scope.as_bytes()))
    )
}
pub(crate) async fn adjust(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    kind: &str,
    scope: &str,
    month: &str,
    delta: (i64, i64),
    limit: Option<i64>,
) -> Result<i64, Error> {
    let id = meter_id(kind, scope, month);
    let current = store.get_in(tx, "meters", &id).await?;
    let version = current.as_ref().map(|row| row.version);
    let mut meter = match current {
        Some(row) => serde_json::from_value(row.data).map_err(|_| Error::Storage)?,
        None => Meter::default(),
    };
    meter.held = meter
        .held
        .checked_add(delta.0)
        .filter(|v| *v >= 0)
        .ok_or(Error::Invalid)?;
    meter.spent = meter.spent.checked_add(delta.1).ok_or(Error::Invalid)?;
    if limit.is_some_and(|max| {
        meter
            .held
            .checked_add(meter.spent)
            .is_none_or(|used| used > max)
    }) {
        return Err(Error::Limit);
    }
    store
        .put_in(
            tx,
            "meters",
            &id,
            serde_json::to_value(&meter).map_err(|_| Error::Storage)?,
            version,
        )
        .await?;
    Ok(meter.spent)
}
/// A key or team whose monthly spend reached its budget's alert threshold.
pub(crate) struct Crossing<'a> {
    pub kind: &'a str,
    pub scope: &'a str,
    pub month: &'a str,
    pub budget: Option<&'a str>,
    pub spent: i64,
    pub threshold: i64,
}
pub(crate) async fn alert(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    c: Crossing<'_>,
) -> Result<(), Error> {
    let id = meter_id(c.kind, c.scope, c.month);
    if store.get_in(tx, "budget_alerts", &id).await?.is_none() {
        let data = serde_json::json!({
            "scope": c.kind, "scope_id": c.scope, "month": c.month, "budget_id": c.budget,
            "threshold_micros": c.threshold, "spent_micros": c.spent,
            "created_at": chrono::Utc::now().to_rfc3339(),
        });
        store.put_in(tx, "budget_alerts", &id, data, None).await?;
    }
    Ok(())
}
