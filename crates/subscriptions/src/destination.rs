use crate::providers::auth_header;
use crate::{
    SubscriptionError,
    accounts::{Account, account},
    catalog::{Auth, Kind, ProviderConfigData, Result, load, now},
    credentials, providers, rotation,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscription_balancing::{Candidate, is_eligible_member};
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_pools::{PoolPreviewData, PoolPreviewParams, SubscriptionPoolConfigData};
use bochi_ai_wire_providers::validated_base_url;
use validator::Validate;

pub struct Destination {
    pub fallback: Option<String>,
    pub base_url: String,
    pub token: Option<String>,
    pub auth_header: &'static str,
    pub account: String,
    pub upstream_model: String,
    pub provider_kind: String,
    pub account_id: Option<String>,
    pub metered: bool,
    pub decisions: Vec<String>,
    pub(crate) provider_id: String,
    pub(crate) provider_version: i64,
    pub(crate) member: Option<(String, String)>,
}

async fn direct(
    store: &RecordStore,
    row: RecordData,
    p: ProviderConfigData,
    model: &str,
    decisions: Vec<String>,
    fallback: Option<String>,
) -> Result<Destination> {
    if !p.enabled || p.kind != Kind::Compatible {
        return Err(SubscriptionError::Unavailable);
    }
    Ok(Destination {
        base_url: validated_base_url(&p)?.to_owned(),
        token: providers::token(store, &row, &p).await?,
        auth_header: auth_header(p.auth),
        provider_id: row.id.clone(),
        provider_version: row.version,
        member: None,
        account: row.id,
        upstream_model: model.into(),
        provider_kind: p.kind.name().into(),
        account_id: None,
        metered: p.metered,
        fallback,
        decisions,
    })
}

struct Pick {
    fallback: Option<String>,
    row: RecordData,
    provider: ProviderConfigData,
    account: Option<(Account, credentials::Tokens)>,
    decisions: Vec<String>,
}

fn unavailable(account: &str) -> Candidate {
    Candidate {
        account: account.to_owned(),
        unavailable: Some("account unavailable"),
        checked_at: None,
        windows: Vec::new(),
    }
}

async fn fallback_pick(
    store: &RecordStore,
    pool: &SubscriptionPoolConfigData,
    reasons: &mut Vec<String>,
) -> Result<Option<Pick>> {
    let Some(fallback) = pool.fallback.clone() else {
        return Ok(None);
    };
    let (r, p) = load::<ProviderConfigData>(store, "providers", &fallback).await?;
    if p.enabled && p.metered && p.kind == Kind::Compatible && p.auth != Auth::None {
        reasons.push(format!("{fallback}: metered fallback permitted"));
        return Ok(Some(Pick {
            fallback: Some(fallback),
            row: r,
            provider: p,
            account: None,
            decisions: reasons.clone(),
        }));
    }
    reasons.push(format!("{fallback}: metered fallback unavailable"));
    Ok(None)
}

async fn verify_selected(
    store: &RecordStore,
    pool: &SubscriptionPoolConfigData,
    selected: &str,
    model: &str,
) -> Result<std::result::Result<(Account, credentials::Tokens), Candidate>> {
    let a = match account(store, selected).await {
        Ok(a) => a,
        Err(
            SubscriptionError::Missing
            | SubscriptionError::Conflict
            | SubscriptionError::Unavailable,
        ) => return Ok(Err(unavailable(selected))),
        Err(err) => return Err(err),
    };
    match crate::candidates::current(store, &a, pool).await {
        Ok((c, Some(tokens))) if is_eligible_member(pool, &c, model, now()) => Ok(Ok((a, tokens))),
        Ok((mut c, _)) => {
            c.unavailable.get_or_insert("no longer eligible");
            Ok(Err(c))
        }
        Err(SubscriptionError::Conflict | SubscriptionError::Unavailable) => {
            Ok(Err(unavailable(selected)))
        }
        Err(err) => Err(err),
    }
}

async fn pick(
    store: &RecordStore,
    id: &str,
    model: &str,
    affinity: Option<&str>,
    commit: bool,
) -> Result<(Option<Pick>, Vec<String>)> {
    let (row, pool) = load::<SubscriptionPoolConfigData>(store, "pools", id).await?;
    let (provider_row, provider) =
        load::<ProviderConfigData>(store, "providers", &pool.provider).await?;
    let mut candidates = crate::candidates::members(store, &pool, &provider_row, &provider).await?;
    let mut reasons;
    let next = loop {
        let choice =
            rotation::select(store, &row, &pool, &candidates, model, affinity, commit).await?;
        reasons = choice.decisions;
        let Some(selected) = choice.account else {
            break fallback_pick(store, &pool, &mut reasons).await?;
        };
        match verify_selected(store, &pool, &selected, model).await? {
            Ok((a, tokens)) => {
                break Some(Pick {
                    fallback: pool.fallback,
                    row: provider_row,
                    provider,
                    account: Some((a, tokens)),
                    decisions: reasons.clone(),
                });
            }
            Err(updated) => match candidates.iter_mut().find(|c| c.account == selected) {
                Some(slot) => *slot = updated,
                None => candidates.push(updated),
            },
        }
    };
    Ok((next, reasons))
}

pub async fn preview_pool(
    store: &RecordStore,
    id: &str,
    q: &PoolPreviewParams,
) -> Result<PoolPreviewData> {
    if q.validate().is_err() {
        return Err(SubscriptionError::Invalid("invalid routing preview"));
    }
    let (pick, decisions) = pick(
        store,
        id,
        q.model.as_deref().unwrap_or(""),
        q.affinity.as_deref(),
        false,
    )
    .await?;
    let (name, metered) = match pick {
        Some(p) => (
            Some(p.account.map(|(a, _)| a.row.id).unwrap_or(p.row.id)),
            p.provider.metered,
        ),
        None => (None, false),
    };
    Ok(PoolPreviewData {
        account: name,
        metered,
        decisions,
    })
}

/// The destination that serves `model` on `target` now, refreshing a credential if it must.
pub async fn resolve(
    store: &RecordStore,
    target: &str,
    model: &str,
    affinity: Option<&str>,
) -> Result<Destination> {
    Unit::new(Operation::GatewayRoute)
        .with_model(model)
        .run_result(choose(store, target, model, affinity))
        .await
}

async fn choose(
    store: &RecordStore,
    target: &str,
    model: &str,
    affinity: Option<&str>,
) -> Result<Destination> {
    if let Some(id) = target.strip_prefix("provider:") {
        let (r, p) = load::<ProviderConfigData>(store, "providers", id).await?;
        return direct(
            store,
            r,
            p,
            model,
            vec![format!("{id}: direct provider")],
            None,
        )
        .await;
    }
    let id = target.strip_prefix("pool:").unwrap_or(target);
    if !target.starts_with("pool:") && store.get("pools", id).await?.is_none() {
        let (r, p) = load::<ProviderConfigData>(store, "providers", id).await?;
        return direct(
            store,
            r,
            p,
            model,
            vec![format!("{id}: direct provider")],
            None,
        )
        .await;
    }
    let (next, decisions) = pick(store, id, model, affinity, true).await?;
    let p = next.ok_or(SubscriptionError::Exhausted(decisions))?;
    let Some((a, token)) = p.account else {
        return direct(store, p.row, p.provider, model, p.decisions, p.fallback).await;
    };
    if token.expires_at.is_some_and(|ts| ts <= now()) {
        return Err(SubscriptionError::Unauthorized);
    }
    Ok(Destination {
        base_url: validated_base_url(&a.provider)?.to_owned(),
        provider_id: a.provider_row.id.clone(),
        provider_version: a.provider_row.version,
        member: Some((a.row.incarnation.clone(), token.generation)),
        token: Some(token.access),
        auth_header: "authorization",
        account: a.row.id,
        upstream_model: model.into(),
        provider_kind: a.provider.kind.name().into(),
        account_id: token.account_id,
        metered: false,
        fallback: p.fallback,
        decisions: p.decisions,
    })
}
