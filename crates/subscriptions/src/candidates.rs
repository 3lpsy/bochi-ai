use crate::{
    SubscriptionError,
    accounts::Account,
    catalog::{self, Kind, ProviderConfigData, Result, SubscriptionAccountConfigData, now},
    credentials::{self, Tokens},
    quotas,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscription_balancing::Candidate;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use sea_orm::TransactionTrait;
use std::collections::HashMap;

struct AccountRef<'a> {
    row: &'a RecordData,
    info: &'a SubscriptionAccountConfigData,
    provider_row: &'a RecordData,
    provider: &'a ProviderConfigData,
}

impl AccountRef<'_> {
    fn base_candidate(&self, pool: &SubscriptionPoolConfigData) -> Candidate {
        let unavailable = if self.info.provider != pool.provider || self.info.plan != pool.plan {
            Some("different provider or plan")
        } else if !self.info.enabled || !self.provider.enabled {
            Some("paused")
        } else {
            None
        };
        Candidate {
            account: self.row.id.clone(),
            unavailable,
            checked_at: None,
            windows: Vec::new(),
        }
    }

    fn apply_reading(
        mut item: Candidate,
        generation: &str,
        expires_at: Option<i64>,
        observation: Option<RecordData>,
    ) -> Candidate {
        let reading = quotas::observation(observation, generation);
        let now = now();
        item.unavailable = if expires_at.is_some_and(|ts| ts <= now) {
            Some("credential expired")
        } else if reading.cooldown_until > now {
            Some("cooling down")
        } else {
            None
        };
        item.checked_at = reading.checked_at;
        item.windows = reading.windows;
        item
    }

    /// Evaluates a member for pool ranking using cached vault metadata without decrypting tokens.
    fn rank_only(
        &self,
        store: &RecordStore,
        pool: &SubscriptionPoolConfigData,
        secret: Option<RecordData>,
        observation: Option<RecordData>,
    ) -> Result<Candidate> {
        let mut item = self.base_candidate(pool);
        if item.unavailable.is_some() {
            return Ok(item);
        }
        let meta = secret
            .map(|row| credentials::metadata(store, self.row, self.provider_row, row))
            .transpose()?
            .flatten();
        let Some(meta) = meta else {
            item.unavailable = Some("sign-in required");
            return Ok(item);
        };
        Ok(Self::apply_reading(
            item,
            &meta.generation,
            meta.expires_at,
            observation,
        ))
    }

    fn evaluate(
        &self,
        store: &RecordStore,
        pool: &SubscriptionPoolConfigData,
        secret: Option<RecordData>,
        observation: Option<RecordData>,
    ) -> Result<(Candidate, Option<Tokens>)> {
        let mut item = self.base_candidate(pool);
        if item.unavailable.is_some() {
            return Ok((item, None));
        }
        let credential = secret
            .map(|row| credentials::open(store, self.row, self.provider_row, row))
            .transpose()?
            .flatten();
        let Some(credential) = credential else {
            item.unavailable = Some("sign-in required");
            return Ok((item, None));
        };
        let tokens = credential.tokens;
        let item = Self::apply_reading(item, &tokens.generation, tokens.expires_at, observation);
        Ok((item, Some(tokens)))
    }
}

pub(crate) async fn current(
    store: &RecordStore,
    account: &Account,
    pool: &SubscriptionPoolConfigData,
) -> Result<(Candidate, Option<Tokens>)> {
    let id = &account.row.incarnation;
    let secret = store.get("sub_secret", id).await?;
    let observation = store.get("sub_quota", id).await?;
    AccountRef {
        row: &account.row,
        info: &account.info,
        provider_row: &account.provider_row,
        provider: &account.provider,
    }
    .evaluate(store, pool, secret, observation)
}

pub(crate) async fn members(
    store: &RecordStore,
    pool: &SubscriptionPoolConfigData,
    provider_row: &RecordData,
    provider: &ProviderConfigData,
) -> Result<Vec<Candidate>> {
    if provider.kind == Kind::Compatible {
        return Err(SubscriptionError::Invalid("subscription provider required"));
    }
    let ids: Vec<_> = pool.members.iter().map(|m| m.account.as_str()).collect();
    let tx = store
        .db()
        .begin()
        .await
        .map_err(|_| SubscriptionError::Storage)?;
    let accounts = store.get_many_in(&tx, "subscriptions", &ids).await?;
    let incarnations: Vec<_> = accounts
        .iter()
        .map(|row| row.incarnation.as_str())
        .collect();
    let mut secrets = by_id(store.get_many_in(&tx, "sub_secret", &incarnations).await?);
    let mut observations = by_id(store.get_many_in(&tx, "sub_quota", &incarnations).await?);
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    let mut candidates = Vec::with_capacity(accounts.len());
    for row in accounts {
        let info = catalog::decode(&row.data)?;
        let member = AccountRef {
            row: &row,
            info: &info,
            provider_row,
            provider,
        };
        let candidate = member.rank_only(
            store,
            pool,
            secrets.remove(&row.incarnation),
            observations.remove(&row.incarnation),
        )?;
        candidates.push(candidate);
    }
    Ok(candidates)
}

fn by_id(rows: Vec<RecordData>) -> HashMap<String, RecordData> {
    rows.into_iter().map(|row| (row.id.clone(), row)).collect()
}
