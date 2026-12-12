use crate::meter::adjust;
use bochi_ai_record_store::{RecordStore, StoreError};
use chrono::{Datelike, Utc};
use sea_orm::DatabaseTransaction;
use serde::{Deserialize, Serialize};

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("budget exhausted")]
    Limit,
    #[error("invalid charge or duplicate reservation")]
    Invalid,
    #[error("accounting unavailable")]
    Storage,
}
impl From<StoreError> for Error {
    fn from(_: StoreError) -> Self {
        Self::Storage
    }
}
impl From<sea_orm::DbErr> for Error {
    fn from(_: sea_orm::DbErr) -> Self {
        Self::Storage
    }
}

#[derive(Clone, Default)]
pub struct Limits {
    pub hard: Option<i64>,
    pub soft: Option<i64>,
    /// The budget that set `soft`, named on the alert when spend crosses it.
    pub budget: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Reservation {
    #[serde(default)]
    alias: String,
    #[serde(default)]
    created_at: String,
    pub(crate) key: String,
    pub(crate) team: String,
    pub(crate) month: String,
    pub(crate) reserved: i64,
    pub(crate) settled: Option<i64>,
    #[serde(default)]
    pub(crate) soft: [Option<i64>; 2],
    #[serde(default)]
    pub(crate) budgets: [Option<String>; 2],
}
pub struct Scope<'a> {
    pub key: &'a str,
    pub team: &'a str,
    pub alias: &'a str,
}
#[derive(Clone)]
pub struct Ledger {
    pub(crate) store: RecordStore,
}
impl Ledger {
    pub fn new(store: RecordStore) -> Self {
        Self { store }
    }
    pub async fn spent(&self, kind: &str, scope: &str) -> Result<i64, Error> {
        let now = Utc::now();
        let month = format!("{:04}-{:02}", now.year(), now.month());
        let id = crate::meter::meter_id(kind, scope, &month);
        Ok(self
            .store
            .get("meters", &id)
            .await?
            .and_then(|r| r.data["spent"].as_i64())
            .unwrap_or(0))
    }
    pub async fn meter_in(
        &self,
        tx: &DatabaseTransaction,
        kind: &str,
        scope: &str,
    ) -> Result<crate::Meter, Error> {
        let month = Utc::now().format("%Y-%m").to_string();
        match self
            .store
            .get_in(tx, "meters", &crate::meter::meter_id(kind, scope, &month))
            .await?
        {
            Some(row) => serde_json::from_value(row.data).map_err(|_| Error::Storage),
            None => Ok(Default::default()),
        }
    }
    /// Both caps are charged for the same dispatch while the caller holds the grant's write lock.
    pub async fn reserve_in(
        &self,
        tx: &DatabaseTransaction,
        id: &str,
        key: &str,
        team: &str,
        estimate: i64,
        limits: [Limits; 2],
    ) -> Result<(), Error> {
        self.reserve_for(
            tx,
            id,
            Scope {
                key,
                team,
                alias: "unknown",
            },
            estimate,
            limits,
        )
        .await
    }
    pub async fn reserve_for(
        &self,
        tx: &DatabaseTransaction,
        id: &str,
        target: Scope<'_>,
        estimate: i64,
        limits: [Limits; 2],
    ) -> Result<(), Error> {
        let Scope { key, team, alias } = target;
        if estimate < 0
            || id.is_empty()
            || id.len() > 128
            || self.store.get_in(tx, "reservations", id).await?.is_some()
        {
            return Err(Error::Invalid);
        }
        let now = Utc::now();
        let charge = Reservation {
            created_at: now.to_rfc3339(),
            alias: alias.into(),
            key: key.into(),
            team: team.into(),
            month: format!("{:04}-{:02}", now.year(), now.month()),
            reserved: estimate,
            settled: None,
            soft: limits.each_ref().map(|v| v.soft),
            budgets: limits.each_ref().map(|v| v.budget.clone()),
        };
        for ((kind, scope), limit) in [("key", key), ("team", team)].into_iter().zip(limits) {
            adjust(
                &self.store,
                tx,
                kind,
                scope,
                &charge.month,
                (estimate, 0),
                limit.hard,
            )
            .await?;
        }
        self.store
            .put_in(
                tx,
                "reservations",
                id,
                serde_json::to_value(charge).map_err(|_| Error::Storage)?,
                None,
            )
            .await?;
        Ok(())
    }
    pub async fn settle(&self, id: &str, actual: i64) -> Result<(), Error> {
        let tx = self.store.begin_write().await?;
        self.settle_in(&tx, id, actual).await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn settle_in(
        &self,
        tx: &DatabaseTransaction,
        id: &str,
        actual: i64,
    ) -> Result<(), Error> {
        if actual < 0 {
            return Err(Error::Invalid);
        }
        let previous = self
            .store
            .get_in(tx, "reservations", id)
            .await?
            .ok_or(Error::Invalid)?;
        let mut charge: Reservation =
            serde_json::from_value(previous.data).map_err(|_| Error::Storage)?;
        if let Some(settled) = charge.settled {
            return if settled == actual {
                Ok(())
            } else {
                Err(Error::Invalid)
            };
        }
        for (((kind, scope), soft), budget) in [("key", &charge.key), ("team", &charge.team)]
            .into_iter()
            .zip(charge.soft)
            .zip(&charge.budgets)
        {
            let spent = adjust(
                &self.store,
                tx,
                kind,
                scope,
                &charge.month,
                (-charge.reserved, actual),
                None,
            )
            .await?;
            if let Some(threshold) = soft.filter(|v| spent >= *v && actual > 0) {
                let crossing = crate::meter::Crossing {
                    kind,
                    scope,
                    month: &charge.month,
                    budget: budget.as_deref(),
                    spent,
                    threshold,
                };
                crate::meter::alert(&self.store, tx, crossing).await?;
            }
        }
        charge.settled = Some(actual);
        self.store
            .put_in(
                tx,
                "reservations",
                id,
                serde_json::to_value(charge).map_err(|_| Error::Storage)?,
                Some(previous.version),
            )
            .await?;
        Ok(())
    }
}
