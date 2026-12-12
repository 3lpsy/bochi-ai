use crate::{
    SubscriptionError,
    catalog::{Result, now},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::{SubscriptionConnectStatusData, SubscriptionConnectedData};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

pub(super) const COLLECTION: &str = "sub_connect";
pub(super) const LIFETIME: i64 = 600;
// Finished sign-ins stay readable this long so a polling page sees the outcome.
const RETAIN: i64 = 600;

#[derive(Clone, Serialize, Deserialize)]
pub(super) enum Outcome {
    Connected(SubscriptionConnectedData),
    Failed(String),
}

/// One pending sign-in, sealed at rest. Only the administrator who started it can read or finish it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Session {
    pub owner: String,
    pub provider: String,
    pub provider_incarnation: String,
    pub provider_version: i64,
    pub verifier: String,
    pub plan: Option<SubscriptionPlan>,
    pub name: Option<String>,
    /// The account a sign-in-again targets; the result must carry its email.
    #[serde(default)]
    pub account: Option<String>,
    pub expires: i64,
    #[serde(default)]
    pub claimed: bool,
    #[serde(default)]
    pub outcome: Option<Outcome>,
}

fn is_state(state: &str) -> bool {
    (16..=128).contains(&state.len())
        && state
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
pub(super) fn key(state: &str) -> Result<String> {
    if !is_state(state) {
        return Err(SubscriptionError::Invalid("invalid sign-in state"));
    }
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(format!("connect:{state}"))))
}

pub(super) async fn load(
    store: &RecordStore,
    owner: &str,
    state: &str,
) -> Result<(RecordData, Session)> {
    let key = key(state)?;
    let row = store
        .get(COLLECTION, &key)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    let sealed = row.data["sealed"]
        .as_str()
        .ok_or(SubscriptionError::Storage)?;
    let session: Session = serde_json::from_slice(&store.open(&key, sealed)?)
        .map_err(|_| SubscriptionError::Storage)?;
    // Another administrator's sign-in is indistinguishable from an unknown one.
    if session.owner != owner {
        return Err(SubscriptionError::Missing);
    }
    Ok((row, session))
}

pub(super) async fn save(
    store: &RecordStore,
    state: &str,
    session: &Session,
    expected: Option<i64>,
) -> Result<RecordData> {
    let key = key(state)?;
    let data = serde_json::to_vec(session).map_err(|_| SubscriptionError::Storage)?;
    let sealed = store.seal(&key, &data)?;
    Ok(store
        .put(
            COLLECTION,
            &key,
            json!({"sealed":sealed,"expires":session.expires}),
            expected,
        )
        .await?)
}

/// Drops sign-ins that ended long enough ago that no page still polls them.
pub(super) async fn prune(store: &RecordStore) -> Result<()> {
    let cutoff = now() - RETAIN;
    for row in store.list(COLLECTION).await? {
        if row.data["expires"].as_i64().is_none_or(|e| e < cutoff) {
            // A concurrent prune or finish may win the row; either way it is handled.
            let _ = store.delete(COLLECTION, &row.id, row.version).await;
        }
    }
    Ok(())
}

pub async fn connect_status(
    store: &RecordStore,
    owner: &str,
    state: &str,
) -> Result<SubscriptionConnectStatusData> {
    let (_, session) = load(store, owner, state).await?;
    Ok(match session.outcome {
        Some(Outcome::Connected(done)) => SubscriptionConnectStatusData::Connected(done),
        Some(Outcome::Failed(message)) => SubscriptionConnectStatusData::Failed { message },
        // A claimed code is mid-exchange; the token request times out well within the grace.
        None if session.expires > now() || (session.claimed && session.expires + 120 > now()) => {
            SubscriptionConnectStatusData::Pending {
                expires_at: session.expires,
            }
        }
        None => SubscriptionConnectStatusData::Expired,
    })
}
