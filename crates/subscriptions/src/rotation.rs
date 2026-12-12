use crate::SubscriptionError;
use crate::catalog::{Result, now};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscription_balancing::{Candidate, Choice, choose};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use sea_orm::ConnectionTrait;
use serde_json::json;
use sha2::{Digest, Sha256};

const PIN_TTL_SECONDS: i64 = 86400;
const PIN_FRESH_THRESHOLD_SECONDS: i64 = PIN_TTL_SECONDS / 2;

struct PinState<'a> {
    preferred: Option<&'a str>,
    fresh: bool,
}

fn pin_state<'a>(
    pinned: Option<&'a RecordData>,
    location: Option<&(String, String)>,
    now: i64,
) -> PinState<'a> {
    let Some(row) = pinned else {
        return PinState {
            preferred: None,
            fresh: false,
        };
    };
    let matches_digest = location.is_some_and(|(_, digest)| row.data["digest"] == digest.as_str());
    let expires_at = row.data["expires_at"].as_i64().unwrap_or(0);
    if !matches_digest || expires_at <= now {
        return PinState {
            preferred: None,
            fresh: false,
        };
    }
    PinState {
        preferred: row.data["account"].as_str(),
        fresh: expires_at > now + PIN_FRESH_THRESHOLD_SECONDS,
    }
}

async fn load_state<C: ConnectionTrait>(
    store: &RecordStore,
    db: &C,
    record: &RecordData,
    weighted: bool,
    location: Option<&(String, String)>,
) -> Result<(Option<RecordData>, Option<RecordData>)> {
    let cursor = if weighted {
        store.get_in(db, "pool_cursor", &record.incarnation).await?
    } else {
        None
    };
    let pinned = if let Some((slot, _)) = location {
        store.get_in(db, "pool_pin", slot).await?
    } else {
        None
    };
    Ok((cursor, pinned))
}

pub(crate) async fn select(
    store: &RecordStore,
    record: &RecordData,
    pool: &SubscriptionPoolConfigData,
    rows: &[Candidate],
    model: &str,
    affinity: Option<&str>,
    commit: bool,
) -> Result<Choice> {
    let affinity = affinity.filter(|s| !s.is_empty() && s.len() <= 1024 && pool.affinity);
    let weighted = pool.strategy == bochi_ai_wire_pools::PoolStrategy::WeightedRoundRobin;
    if !weighted && affinity.is_none() {
        return Ok(choose(pool, rows, model, now(), 0, None));
    }
    let digest = affinity.map(|s| Sha256::digest(s.as_bytes()));
    // Pins are exact-match bounded slots; a collision evicts an old pin without joining sessions.
    let location = digest.as_ref().map(|h| {
        (
            format!("{}-{:02x}", record.incarnation, h[0]),
            URL_SAFE_NO_PAD.encode(h),
        )
    });
    if !commit || location.is_some() {
        let now = now();
        let (cursor, pinned) =
            load_state(store, store.db(), record, weighted, location.as_ref()).await?;
        let turn = cursor
            .as_ref()
            .and_then(|r| r.data["turn"].as_u64())
            .unwrap_or(0);
        let pin = pin_state(pinned.as_ref(), location.as_ref(), now);
        let choice = choose(pool, rows, model, now, turn, pin.preferred);
        let needs_write = commit
            && choice.account.as_deref().is_some_and(|selected| {
                (weighted && pin.preferred != Some(selected))
                    || (location.is_some() && !(pin.preferred == Some(selected) && pin.fresh))
            });
        if !needs_write {
            return Ok(choice);
        }
    }
    let tx = store.begin_write().await?;
    let now = now();
    let (cursor, pinned) = load_state(store, &tx, record, weighted, location.as_ref()).await?;
    let turn = cursor
        .as_ref()
        .and_then(|r| r.data["turn"].as_u64())
        .unwrap_or(0);
    let pin = pin_state(pinned.as_ref(), location.as_ref(), now);
    let choice = choose(pool, rows, model, now, turn, pin.preferred);
    if let Some(selected) = choice.account.as_deref() {
        if weighted && pin.preferred != Some(selected) {
            store
                .put_in(
                    &tx,
                    "pool_cursor",
                    &record.incarnation,
                    json!({"turn":turn.wrapping_add(1)}),
                    cursor.map(|r| r.version),
                )
                .await?;
        }
        if let Some((slot, digest)) = location
            && !(pin.preferred == Some(selected) && pin.fresh)
        {
            store
                .put_in(
                    &tx,
                    "pool_pin",
                    &slot,
                    json!({"digest":digest,"account":selected,"expires_at":now+PIN_TTL_SECONDS}),
                    pinned.map(|r| r.version),
                )
                .await?;
        }
    }
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(choice)
}
