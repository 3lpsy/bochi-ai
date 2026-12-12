use super::ids::{account_id, free_id};
use super::pool_moves::move_pools;
use crate::{
    SubscriptionError::{self, Invalid},
    catalog::{Kind, Result, SubscriptionAccountConfigData, decode, now},
    credentials::{self, Identity, Tokens},
    links::validate_links_in,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::{PlanSource, PoolMovesData};
use sea_orm::DatabaseTransaction;

pub(super) struct Linked {
    pub id: String,
    pub created: bool,
    pub plan: SubscriptionPlan,
    pub plan_source: PlanSource,
    /// The stored plan this sign-in replaced, when the provider reported another.
    pub previous_plan: Option<SubscriptionPlan>,
    pub pool_moves: PoolMovesData,
}

/// Which account a sign-in or upload lands on.
#[derive(Clone, Copy)]
pub(super) enum Target<'a> {
    /// The provider's account with the same email, else a new one.
    Match,
    /// Sign in again as this account; refused unless the same email comes back.
    Account(&'a str),
    /// The operator named this account for a file that carries no email.
    Named(&'a str),
    /// A new account even when no email tells it apart.
    New,
}

/// The plan for a new account: what the token says, else what the operator chose, else the
/// cheapest plan that can use the provider's CLI.
fn plan_for(
    kind: Kind,
    detected: Option<SubscriptionPlan>,
    chosen: Option<SubscriptionPlan>,
) -> (SubscriptionPlan, PlanSource) {
    match (detected, chosen) {
        (Some(p), _) => (p, PlanSource::Detected),
        (None, Some(p)) => (p, PlanSource::Chosen),
        (None, None) if kind == Kind::Codex => (SubscriptionPlan::Plus, PlanSource::Default),
        (None, None) if kind == Kind::Antigravity => (SubscriptionPlan::Free, PlanSource::Default),
        (None, None) => (SubscriptionPlan::Pro, PlanSource::Default),
    }
}

/// What a finished sign-in or upload knows about the account it should land on.
pub(super) struct SignIn<'a> {
    pub kind: Kind,
    pub who: &'a Identity,
    pub plan: Option<SubscriptionPlan>,
    pub name: Option<String>,
    pub target: Target<'a>,
}

/// Saves the credential on the account that signed in: the targeted account, the provider's
/// account with the same email, or a new one. One transaction, so no account appears without it.
/// A plan the provider reports replaces a different stored one.
pub(super) async fn link(
    store: &RecordStore,
    provider: &RecordData,
    sign_in: SignIn<'_>,
    token: &Tokens,
) -> Result<Linked> {
    let SignIn {
        kind,
        who,
        plan: chosen,
        name,
        target,
    } = sign_in;
    let tx = store.begin_write().await?;
    let existing = match target {
        Target::Account(id) | Target::Named(id) => {
            let row = store
                .get_in(&tx, "subscriptions", id)
                .await?
                .ok_or(SubscriptionError::Missing)?;
            let a = decode::<SubscriptionAccountConfigData>(&row.data)?;
            if a.provider != provider.id {
                return Err(Invalid("That account belongs to another provider."));
            }
            let named = matches!(target, Target::Named(_));
            match (&a.email, &who.email) {
                (Some(known), Some(signed)) if known == signed => {}
                (_, None) if named => {}
                (Some(_), _) => {
                    return Err(Invalid(
                        "A different account signed in. Sign in with this account's email, or connect the other account as a new one.",
                    ));
                }
                (None, _) => {}
            }
            Some((row, a))
        }
        Target::Match => match &who.email {
            Some(email) => by_email(store, &tx, &provider.id, email).await?,
            None => None,
        },
        Target::New => None,
    };
    let linked = match existing {
        Some((row, a)) => update(store, &tx, row, a, who).await?,
        None => {
            let (plan, plan_source) = plan_for(kind, who.plan, chosen);
            let id = free_id(store, &tx, &account_id(kind, who.email.as_deref())).await?;
            let data = serde_json::to_value(SubscriptionAccountConfigData {
                name: name.or_else(|| who.email.clone().filter(|e| e.len() <= 128)),
                provider: provider.id.clone(),
                plan,
                enabled: true,
                email: who.email.clone(),
            })
            .map_err(|_| SubscriptionError::Storage)?;
            validate_links_in(store, &tx, "subscriptions", &data).await?;
            store.put_in(&tx, "subscriptions", &id, data, None).await?;
            Linked {
                id,
                created: true,
                plan,
                plan_source,
                previous_plan: None,
                pool_moves: PoolMovesData::default(),
            }
        }
    };
    let row = store
        .get_in(&tx, "subscriptions", &linked.id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    let old = store.get_in(&tx, "sub_secret", &row.incarnation).await?;
    if old
        .as_ref()
        .and_then(|r| r.data["lease_until"].as_i64())
        .is_some_and(|until| until > now())
    {
        return Err(SubscriptionError::Conflict);
    }
    credentials::save_in(store, &tx, &row, provider, token, old.map(|r| r.version)).await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(linked)
}

async fn by_email(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    provider: &str,
    email: &str,
) -> Result<Option<(RecordData, SubscriptionAccountConfigData)>> {
    for row in store.list_in(tx, "subscriptions").await? {
        if let Ok(a) = decode::<SubscriptionAccountConfigData>(&row.data)
            && a.provider == provider
            && a.email.as_deref() == Some(email)
        {
            return Ok(Some((row, a)));
        }
    }
    Ok(None)
}

// Fills a missing email and takes the plan the provider reports, moving the account's pools
// with it; the name stays the operator's.
async fn update(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    row: RecordData,
    mut a: SubscriptionAccountConfigData,
    who: &Identity,
) -> Result<Linked> {
    let previous_plan = who.plan.filter(|p| *p != a.plan).map(|_| a.plan);
    let plan_source = match who.plan {
        Some(_) => PlanSource::Detected,
        None => PlanSource::Chosen,
    };
    let fill_email = a.email.is_none() && who.email.is_some();
    if previous_plan.is_some() || fill_email {
        a.plan = who.plan.unwrap_or(a.plan);
        if fill_email {
            a.email = who.email.clone();
        }
        let data = serde_json::to_value(&a).map_err(|_| SubscriptionError::Storage)?;
        validate_links_in(store, tx, "subscriptions", &data).await?;
        store
            .put_in(tx, "subscriptions", &row.id, data, Some(row.version))
            .await?;
    }
    let pool_moves = match previous_plan {
        Some(_) => move_pools(store, tx, &row.id, &a.provider, a.plan).await?,
        None => PoolMovesData::default(),
    };
    Ok(Linked {
        id: row.id,
        created: false,
        plan: a.plan,
        plan_source,
        previous_plan,
        pool_moves,
    })
}
