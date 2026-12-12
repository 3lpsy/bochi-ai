use crate::{Error, Ledger, Limits, ledger::Reservation, meter::adjust};
use sea_orm::DatabaseTransaction;

impl Ledger {
    /// Raises an open hold to `estimate` under the current hard caps, for a request that moves
    /// from plan traffic to a metered destination. A refusal leaves the caller's transaction to
    /// roll back.
    pub async fn raise_in(
        &self,
        tx: &DatabaseTransaction,
        id: &str,
        estimate: i64,
        limits: [Limits; 2],
    ) -> Result<(), Error> {
        let previous = self
            .store
            .get_in(tx, "reservations", id)
            .await?
            .ok_or(Error::Invalid)?;
        let mut charge: Reservation =
            serde_json::from_value(previous.data).map_err(|_| Error::Storage)?;
        if charge.settled.is_some() || estimate < charge.reserved {
            return Err(Error::Invalid);
        }
        let delta = estimate - charge.reserved;
        if delta == 0 {
            return Ok(());
        }
        charge.soft = limits.each_ref().map(|v| v.soft);
        charge.budgets = limits.each_ref().map(|v| v.budget.clone());
        for ((kind, scope), limit) in [("key", &charge.key), ("team", &charge.team)]
            .into_iter()
            .zip(limits)
        {
            adjust(
                &self.store,
                tx,
                kind,
                scope,
                &charge.month,
                (delta, 0),
                limit.hard,
            )
            .await?;
        }
        charge.reserved = estimate;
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

#[cfg(test)]
mod tests {
    use crate::{Error, Ledger, Limits, Meter};
    use bochi_ai_record_store::RecordStore;

    fn capped(key: i64, team: i64) -> [Limits; 2] {
        [key, team].map(|hard| Limits {
            hard: Some(hard),
            ..Default::default()
        })
    }
    async fn ledger(dir: &tempfile::TempDir) -> Ledger {
        let store = RecordStore::connect(&dir.path().join("db"), &[7; 32])
            .await
            .unwrap();
        Ledger::new(store)
    }
    async fn hold(ledger: &Ledger, id: &str, estimate: i64, limits: [Limits; 2]) {
        let tx = ledger.store.begin_write().await.unwrap();
        ledger
            .reserve_in(&tx, id, "key-a", "team-a", estimate, limits)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    async fn raise(ledger: &Ledger, id: &str, to: i64, limits: [Limits; 2]) -> Result<(), Error> {
        let tx = ledger.store.begin_write().await.unwrap();
        ledger.raise_in(&tx, id, to, limits).await?;
        tx.commit().await.map_err(Error::from)
    }
    async fn meter(ledger: &Ledger, kind: &str, scope: &str) -> Meter {
        let tx = ledger.store.begin_write().await.unwrap();
        ledger.meter_in(&tx, kind, scope).await.unwrap()
    }

    #[tokio::test]
    async fn a_raise_holds_the_difference_and_settlement_releases_all_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = ledger(&dir).await;
        hold(&ledger, "plan", 0, capped(1000, 1000)).await;
        raise(&ledger, "plan", 600, capped(1000, 1000))
            .await
            .unwrap();
        for (kind, scope) in [("key", "key-a"), ("team", "team-a")] {
            assert_eq!(meter(&ledger, kind, scope).await.held, 600);
        }
        // Raising to the amount already held changes nothing.
        raise(&ledger, "plan", 600, capped(1000, 1000))
            .await
            .unwrap();
        ledger.settle("plan", 250).await.unwrap();
        let team = meter(&ledger, "team", "team-a").await;
        assert_eq!((team.held, team.spent), (0, 250));
    }

    #[tokio::test]
    async fn a_raise_over_either_cap_is_refused_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = ledger(&dir).await;
        hold(&ledger, "other", 500, capped(1000, 1000)).await;
        hold(&ledger, "plan", 0, capped(1000, 1000)).await;
        // The key cap would fit; the team cap, lowered since admission, does not.
        let refused = raise(&ledger, "plan", 400, capped(1000, 800)).await;
        assert!(matches!(refused, Err(Error::Limit)));
        for (kind, scope) in [("key", "key-a"), ("team", "team-a")] {
            assert_eq!(meter(&ledger, kind, scope).await.held, 500);
        }
        // The hold is still open at zero, so the request settles without a charge.
        ledger.settle("plan", 0).await.unwrap();
        assert_eq!(meter(&ledger, "team", "team-a").await.spent, 0);
    }

    #[tokio::test]
    async fn only_an_open_hold_can_be_raised_and_never_lowered() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = ledger(&dir).await;
        let open = || capped(1000, 1000);
        assert!(matches!(
            raise(&ledger, "missing", 10, open()).await,
            Err(Error::Invalid)
        ));
        hold(&ledger, "held", 300, open()).await;
        assert!(matches!(
            raise(&ledger, "held", 200, open()).await,
            Err(Error::Invalid)
        ));
        ledger.settle("held", 100).await.unwrap();
        assert!(matches!(
            raise(&ledger, "held", 400, open()).await,
            Err(Error::Invalid)
        ));
    }
}
