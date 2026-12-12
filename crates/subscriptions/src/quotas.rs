use crate::{
    SubscriptionError,
    accounts::{Account, account},
    catalog::{Kind, Result, now},
    credentials, quota, remote,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_subscriptions::QuotaWindowData;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Observation {
    generation: String,
    probe_id: Option<String>,
    pub checked_at: Option<i64>,
    pub windows: Vec<QuotaWindowData>,
    pub cooldown_until: i64,
    pub last_attempt: i64,
    pub refresh_error: Option<String>,
    pub quota_error: Option<String>,
    pub refresh_retry_at: i64,
    pub refresh_needed: bool,
}
pub(crate) async fn read(
    store: &RecordStore,
    a: &Account,
    generation: &str,
) -> Result<Observation> {
    let value = store.get("sub_quota", &a.row.incarnation).await?;
    Ok(observation(value, generation))
}
pub(crate) fn observation(
    value: Option<bochi_ai_wire_meta::RecordData>,
    generation: &str,
) -> Observation {
    value
        .and_then(|r| serde_json::from_value::<Observation>(r.data).ok())
        .filter(|entry| entry.generation == generation)
        .unwrap_or_else(|| Observation {
            generation: generation.to_owned(),
            ..Default::default()
        })
}
async fn change(
    store: &RecordStore,
    a: &Account,
    generation: &str,
    token: &str,
    update: impl FnOnce(&mut Observation) -> Result<()>,
) -> Result<()> {
    let tx = store.begin_write().await?;
    let credential = credentials::load_in(store, &tx, &a.row, &a.provider_row).await?;
    if credential.is_none_or(|c| c.tokens.generation != generation || c.tokens.access != token) {
        return Err(SubscriptionError::Conflict);
    }
    let old = store.get_in(&tx, "sub_quota", &a.row.incarnation).await?;
    let mut value = old
        .as_ref()
        .and_then(|r| serde_json::from_value::<Observation>(r.data.clone()).ok())
        .filter(|o| o.generation == generation)
        .unwrap_or_else(|| Observation {
            generation: generation.into(),
            ..Default::default()
        });
    update(&mut value)?;
    store
        .put_in(
            &tx,
            "sub_quota",
            &a.row.incarnation,
            serde_json::to_value(value).map_err(|_| SubscriptionError::Storage)?,
            old.map(|r| r.version),
        )
        .await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(())
}
pub(crate) async fn reset(
    store: &RecordStore,
    a: &Account,
    token: &credentials::Tokens,
) -> Result<()> {
    change(store, a, &token.generation, &token.access, |v| {
        v.refresh_error = None;
        v.refresh_retry_at = 0;
        v.cooldown_until = 0;
        v.refresh_needed = false;
        Ok(())
    })
    .await
}
pub(crate) async fn refresh_error(
    store: &RecordStore,
    a: &Account,
    token: &credentials::Tokens,
    err: &SubscriptionError,
) -> Result<()> {
    change(store, a, &token.generation, &token.access, |v| {
        v.refresh_error = Some(err.to_string());
        v.refresh_retry_at = if matches!(err, SubscriptionError::Unauthorized) {
            i64::MAX
        } else {
            now() + 120
        };
        Ok(())
    })
    .await
}
pub(crate) async fn clear_refresh_error(
    store: &RecordStore,
    a: &Account,
    token: &credentials::Tokens,
) -> Result<()> {
    change(store, a, &token.generation, &token.access, |v| {
        v.refresh_error = None;
        v.refresh_retry_at = 0;
        v.cooldown_until = 0;
        v.refresh_needed = false;
        Ok(())
    })
    .await
}
pub async fn note_failure(
    store: &RecordStore,
    dst: &crate::Destination,
    status: u16,
    retry_after_seconds: Option<u64>,
) -> Result<()> {
    let fallback = match status {
        401 | 403 => 300,
        429 => 60,
        500..=599 => 20,
        _ => return Ok(()),
    };
    let (Some((incarnation, generation)), Some(token)) = (&dst.member, dst.token.as_deref()) else {
        return Ok(());
    };
    let a = account(store, &dst.account).await?;
    if *incarnation != a.row.incarnation || dst.provider_id != a.provider_row.id {
        return Ok(());
    }
    let delay = retry_after_seconds.unwrap_or(fallback).clamp(1, 86400) as i64;
    match change(store, &a, generation, token, |v| {
        v.cooldown_until = v.cooldown_until.max(now() + delay);
        if status == 401 {
            v.refresh_needed = true;
        }
        Ok(())
    })
    .await
    {
        Err(SubscriptionError::Conflict) => Ok(()),
        result => result,
    }
}
/// Antigravity keeps its quota on a second API behind a separately scoped token, which Bochi
/// does not hold. Its accounts cool down on a rate-limit reply instead.
pub(crate) fn is_quota_reported(kind: Kind) -> bool {
    matches!(kind, Kind::Codex | Kind::Claude)
}
pub(crate) async fn probe(store: &RecordStore, a: &Account) -> Result<Vec<QuotaWindowData>> {
    probe_using(store, a, remote::client()?).await
}
pub(crate) async fn probe_using(
    store: &RecordStore,
    a: &Account,
    cli: &reqwest::Client,
) -> Result<Vec<QuotaWindowData>> {
    Unit::new(Operation::ProviderQuota)
        .with_destination(a.provider.kind.name())
        .run_result(read_quota(store, a, cli))
        .await
}
async fn read_quota(
    store: &RecordStore,
    a: &Account,
    cli: &reqwest::Client,
) -> Result<Vec<QuotaWindowData>> {
    if !a.provider.enabled || !a.info.enabled {
        return Err(SubscriptionError::Unavailable);
    }
    if !is_quota_reported(a.provider.kind) {
        return Err(SubscriptionError::Invalid(
            "This provider reports no quota Bochi can read.",
        ));
    }
    let c = credentials::load(store, &a.row, &a.provider_row)
        .await?
        .ok_or(SubscriptionError::Unauthorized)?;
    if c.tokens.expires_at.is_some_and(|exp| exp <= now()) {
        return Err(SubscriptionError::Unauthorized);
    }
    let probe_id = uuid::Uuid::new_v4().to_string();
    change(store, a, &c.tokens.generation, &c.tokens.access, |v| {
        v.probe_id = Some(probe_id.clone());
        v.last_attempt = now();
        Ok(())
    })
    .await?;
    let request = match a.provider.kind {
        Kind::Codex => {
            let req = cli.get("https://chatgpt.com/backend-api/wham/usage");
            if let Some(id) = &c.tokens.account_id {
                req.header("chatgpt-account-id", id)
            } else {
                req
            }
        }
        Kind::Claude => cli
            .get("https://api.anthropic.com/api/oauth/usage")
            .header("anthropic-beta", "oauth-2025-04-20"),
        _ => return Err(SubscriptionError::Invalid("subscription required")),
    }
    .bearer_auth(&c.tokens.access);
    let result = remote::json(request)
        .await
        .and_then(|v| quota::windows(a.provider.kind, &v, now()));
    change(store, a, &c.tokens.generation, &c.tokens.access, |v| {
        if v.probe_id.as_deref() != Some(&probe_id) {
            return Err(SubscriptionError::Conflict);
        }
        v.probe_id = None;
        match &result {
            Ok(windows) => {
                v.windows = windows.clone();
                v.checked_at = Some(now());
                v.quota_error = None;
            }
            Err(e) => v.quota_error = Some(e.to_string()),
        }
        Ok(())
    })
    .await?;
    result
}
pub async fn probe_quota(
    store: &RecordStore,
    id: &str,
    transport: &remote::Transport,
) -> Result<Vec<QuotaWindowData>> {
    let a = account(store, id).await?;
    probe_using(store, &a, transport.subscription()?).await
}
