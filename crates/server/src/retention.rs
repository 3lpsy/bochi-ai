use bochi_ai_access::Access;
use bochi_ai_queries::History;
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_policy::GatewaySettingsConfigData;
use chrono::{DateTime, Duration, Utc};

const STALE_RESERVATION_HOURS: i64 = 2;
const SETTLED_RESERVATION_RETENTION_HOURS: i64 = 24;
const SWEEP_INTERVAL_SECS: u64 = 900;
const FULL_RETENTION_TICKS: u32 = 4;

pub fn start_retention(store: RecordStore, access: Access) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = 0u32;
        loop {
            let full = tick.is_multiple_of(FULL_RETENTION_TICKS);
            let job = if full { "full" } else { "reservations" };
            let sweep = sweep(&store, &access, full);
            // Each pass has warned already; the span is marked failed with the count.
            let _ = Unit::new(Operation::WorkerRetention)
                .with_job(job)
                .run_result(sweep)
                .await;
            tick = tick.wrapping_add(1);
            tokio::time::sleep(std::time::Duration::from_secs(SWEEP_INTERVAL_SECS)).await
        }
    })
}

/// One sweep: abandoned holds every time, the retention passes when `full`. Every pass runs;
/// `Err` says how many fell short.
async fn sweep(store: &RecordStore, access: &Access, full: bool) -> Result<(), String> {
    let cutoff = Utc::now() - Duration::hours(STALE_RESERVATION_HOURS);
    let mut incomplete = 0;
    if sweep_stale_reservations(store, access, cutoff)
        .await
        .is_err()
    {
        tracing::warn!("stale reservation sweep incomplete");
        incomplete += 1;
    }
    if full {
        let passes = [
            (prune(store).await.is_ok(), "retention scan incomplete"),
            (
                bochi_ai_access::prune(store).await.is_ok(),
                "session cleanup incomplete",
            ),
            (
                bochi_ai_continuations::prune(store).await.is_ok(),
                "response history cleanup incomplete",
            ),
            (
                bochi_ai_request_logs::maintain(store).await.is_ok(),
                "request capture maintenance incomplete",
            ),
        ];
        for (is_done, warning) in passes {
            if !is_done {
                tracing::warn!("{warning}");
                incomplete += 1;
            }
        }
    }
    if incomplete == 0 {
        Ok(())
    } else {
        Err(format!("{incomplete} retention passes incomplete"))
    }
}

async fn prune(s: &RecordStore) -> Result<(), StoreError> {
    let cfg = s
        .get("settings", "gateway")
        .await?
        .and_then(|r| serde_json::from_value::<GatewaySettingsConfigData>(r.data).ok())
        .unwrap_or_default();
    let today = Utc::now().date_naive();
    for (kind, days) in [
        (History::Request, cfg.request_retention_days),
        (History::DailyUsage, cfg.usage_retention_days),
    ] {
        bochi_ai_queries::prune_before(s.db(), kind, today - Duration::days(i64::from(days)))
            .await?;
    }
    bochi_ai_queries::prune_settled_reservations(
        s.db(),
        Utc::now() - Duration::hours(SETTLED_RESERVATION_RETENTION_HOURS),
    )
    .await?;
    Ok(())
}

fn reservation_created_at(id: &str, data: &serde_json::Value) -> Option<DateTime<Utc>> {
    data["created_at"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
        .or_else(|| {
            id.strip_prefix("req_")?
                .split_once('_')?
                .0
                .parse()
                .ok()
                .and_then(DateTime::from_timestamp_millis)
        })
}

/// Settle abandoned reservations past the max request timeout so held budget is returned.
pub(crate) async fn sweep_stale_reservations(
    store: &RecordStore,
    access: &Access,
    cutoff: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let mut swept = 0;
    let mut cursor = None;
    loop {
        let rows = bochi_ai_queries::unsettled(store.db(), cursor.as_deref(), 128).await?;
        if rows.is_empty() {
            return Ok(swept);
        }
        for row in rows {
            cursor = Some(row.id.clone());
            let Some(created_at) = reservation_created_at(&row.id, &row.data) else {
                continue;
            };
            if created_at >= cutoff {
                continue;
            }
            let tx = store.begin_write().await?;
            let Some(current) = store.get_in(&tx, "reservations", &row.id).await? else {
                continue;
            };
            if !current.data["settled"].is_null() {
                continue;
            }
            let charged = match store.get_in(&tx, "requests", &row.id).await? {
                Some(req) => req.data["spend_micros"]
                    .as_i64()
                    .filter(|n| *n >= 0)
                    .unwrap_or(0),
                None => 0,
            };
            access
                .settle_in(&tx, &row.id, charged)
                .await
                .map_err(|_| StoreError::Database)?;
            tx.commit().await?;
            tracing::warn!(request_id = %row.id, "swept stale unsettled reservation");
            swept += 1;
        }
    }
}
