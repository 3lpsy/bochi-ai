use crate::{
    accounts::{Account, account},
    catalog::{Result, now},
    credentials, oauth, oauth_config, quotas,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_policy::GatewaySettingsConfigData;
use bochi_ai_wire_subscriptions::{SubscriptionHealthData, SubscriptionStatusData};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::task::JoinHandle;

const MONITOR_CONCURRENCY: usize = 6;

async fn settings(store: &RecordStore) -> Result<GatewaySettingsConfigData> {
    let raw = store.get("settings", "gateway").await?;
    Ok(raw
        .and_then(|r| serde_json::from_value(r.data).ok())
        .unwrap_or_default())
}
pub async fn account_status(store: &RecordStore) -> Result<Vec<SubscriptionStatusData>> {
    let cfg = settings(store).await?;
    let mut result = vec![];
    for row in store.list("subscriptions").await? {
        let Ok(a) = account(store, &row.id).await else {
            result.push(SubscriptionStatusData {
                id: row.id,
                windows: vec![],
                has_credential: false,
                needs_sign_in: true,
                last_error: Some("provider unavailable".into()),
                health: None,
            });
            continue;
        };
        let credential = match credentials::load(store, &a.row, &a.provider_row).await {
            Ok(credential) => credential,
            Err(err) => {
                tracing::warn!(account = %row.id, error = %err, "subscription credential load failed");
                result.push(SubscriptionStatusData {
                    id: row.id,
                    windows: vec![],
                    has_credential: false,
                    needs_sign_in: true,
                    last_error: Some(err.to_string()),
                    health: None,
                });
                continue;
            }
        };
        let expiry = credential.as_ref().and_then(|c| c.tokens.expires_at);
        let q = match &credential {
            Some(c) => match quotas::read(store, &a, &c.tokens.generation).await {
                Ok(q) => q,
                Err(err) => {
                    tracing::warn!(account = %row.id, error = %err, "subscription quota read failed");
                    let mut obs = quotas::Observation::default();
                    obs.quota_error = Some(err.to_string());
                    obs
                }
            },
            None => Default::default(),
        };
        let needs_sign_in = credential.as_ref().is_none_or(|c| {
            q.refresh_retry_at == i64::MAX
                || ((c.tokens.refresh.is_none() || oauth_config::client_id(&a.provider).is_err())
                    && expiry.is_some_and(|ts| ts <= now()))
        });
        let refresh_alert = cfg.alert_refresh_failure && q.refresh_error.is_some();
        result.push(SubscriptionStatusData {
            id: row.id,
            windows: q.windows,
            has_credential: credential.is_some(),
            needs_sign_in,
            last_error: q.refresh_error.or(q.quota_error),
            health: Some(SubscriptionHealthData {
                expires_at: expiry,
                checked_at: q.checked_at,
                cooldown_until: q.cooldown_until,
                refresh_alert,
                expiry_warning: expiry
                    .is_some_and(|ts| ts <= now() + i64::from(cfg.expiry_warning_hours) * 3600),
            }),
        });
    }
    Ok(result)
}

/// What one account needs from its provider this pass.
struct Due {
    account: Account,
    refresh: bool,
    probe: bool,
}

/// Reads an account's state and says what it is due, if anything.
async fn due(store: &RecordStore, id: &str, poll: i64) -> Option<Due> {
    let a = account(store, id).await.ok()?;
    if !a.info.enabled || !a.provider.enabled {
        return None;
    }
    let c = match credentials::load(store, &a.row, &a.provider_row).await {
        Ok(Some(c)) => c,
        Ok(None) => return None,
        Err(err) => {
            tracing::warn!(account = %id, error = %err, "subscription credential load failed");
            return None;
        }
    };
    let obs = match quotas::read(store, &a, &c.tokens.generation).await {
        Ok(obs) => obs,
        Err(err) => {
            tracing::warn!(account = %id, error = %err, "subscription quota read failed");
            return None;
        }
    };
    let needs_refresh =
        obs.refresh_needed || c.tokens.expires_at.is_some_and(|ts| ts <= now() + 300);
    let refresh = needs_refresh
        && oauth_config::client_id(&a.provider).is_ok()
        && c.tokens.refresh.is_some()
        && !c.is_refreshing()
        && obs.refresh_retry_at <= now();
    let probe = quotas::is_quota_reported(a.provider.kind)
        && obs.last_attempt.saturating_add(poll) <= now();
    (refresh || probe).then_some(Due {
        account: a,
        refresh,
        probe,
    })
}

async fn serve(store: &RecordStore, due: Due) {
    if due.refresh {
        let _ = oauth::refresh(store, &due.account).await;
    }
    if due.probe {
        let _ = quotas::probe(store, &due.account).await;
    }
}

/// One monitor pass. The accounts due a refresh or a quota read are served as one traced
/// worker unit; a pass with none due starts no span.
pub(crate) async fn cycle(store: &RecordStore) -> Result<()> {
    let cfg = settings(store).await?;
    let poll = i64::from(cfg.quota_poll_minutes.max(1)) * 60;
    let rows = store.list("subscriptions").await?;
    let dues = std::sync::Mutex::new(Vec::new());
    futures_util::stream::iter(rows)
        .for_each_concurrent(Some(MONITOR_CONCURRENCY), |row| {
            let dues = &dues;
            async move {
                if let Some(found) = due(store, &row.id, poll).await {
                    dues.lock().unwrap_or_else(|e| e.into_inner()).push(found);
                }
            }
        })
        .await;
    let dues = dues.into_inner().unwrap_or_else(|e| e.into_inner());
    if dues.is_empty() {
        return Ok(());
    }
    let count = dues.len();
    // Boxed as a trait object: the concurrent closure's future is otherwise too general to spawn.
    let work: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> = Box::pin(
        futures_util::stream::iter(dues)
            .for_each_concurrent(Some(MONITOR_CONCURRENCY), |due| serve(store, due)),
    );
    Unit::new(Operation::WorkerSubscriptions)
        .with_items(count)
        .run(work)
        .await;
    Ok(())
}
pub fn start_monitor(store: RecordStore) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            if cycle(&store).await.is_err() {
                tracing::warn!("subscription monitor storage unavailable");
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    })
}
