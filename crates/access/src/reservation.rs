use crate::{Access, AccessError, KeyAccess, team::Team, validation::decode};
use bochi_ai_accounting::Limits;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_keys::VirtualKeyData;
use sea_orm::DatabaseTransaction;

impl Access {
    /// Rechecks the key binding, team and model grant under the write lock and returns the caps
    /// a hold for this request must fit.
    async fn caps(
        &self,
        tx: &DatabaseTransaction,
        principal: &KeyAccess,
        model: &str,
    ) -> Result<[Limits; 2], AccessError> {
        let lookup = self
            .store
            .get_in(tx, "key_hash", &principal.hash)
            .await?
            .ok_or(AccessError::Unauthorized)?;
        if lookup.data.as_str() != Some(principal.key_id.as_str()) {
            return Err(AccessError::Unauthorized);
        }
        let key: VirtualKeyData = decode(
            self.store
                .get_in(tx, "keys", &principal.key_id)
                .await?
                .ok_or(AccessError::Unauthorized)?
                .data,
        )?;
        if key.team_id != principal.team_id {
            return Err(AccessError::Forbidden);
        }
        let team: Team = decode(
            self.store
                .get_in(tx, "teams", &key.team_id)
                .await?
                .ok_or(AccessError::Forbidden)?
                .data,
        )?;
        if !bochi_ai_guards::is_model_allowed(&crate::key::grants(&key, &team)?, model) {
            return Err(AccessError::Forbidden);
        }
        self.ensure_owner(tx, &key).await?;
        crate::budget::limits(self, tx, &key, &team).await
    }
    pub async fn reserve(
        &self,
        principal: &KeyAccess,
        model: &str,
        request_id: &str,
        estimated_micros: i64,
    ) -> Result<(), AccessError> {
        let hold = async {
            let tx = self.store.begin_write().await?;
            let caps = self.caps(&tx, principal, model).await?;
            self.ledger
                .reserve_for(
                    &tx,
                    request_id,
                    bochi_ai_accounting::Scope {
                        key: &principal.key_id,
                        team: &principal.team_id,
                        alias: model,
                    },
                    estimated_micros,
                    caps,
                )
                .await?;
            tx.commit().await?;
            Ok(())
        };
        Unit::new(Operation::UsageReserve)
            .with_team(&principal.team_id)
            .run_result(hold)
            .await
    }
    /// Raises a request's open hold to `estimated_micros` before it moves to a metered
    /// destination, with the same grant and budget checks as `reserve`.
    pub async fn raise(
        &self,
        principal: &KeyAccess,
        model: &str,
        request_id: &str,
        estimated_micros: i64,
    ) -> Result<(), AccessError> {
        let raise = async {
            let tx = self.store.begin_write().await?;
            let caps = self.caps(&tx, principal, model).await?;
            self.ledger
                .raise_in(&tx, request_id, estimated_micros, caps)
                .await?;
            tx.commit().await?;
            Ok(())
        };
        Unit::new(Operation::UsageReserve)
            .with_team(&principal.team_id)
            .with_job("raise")
            .run_result(raise)
            .await
    }
    pub async fn settle(&self, request_id: &str, actual_micros: i64) -> Result<(), AccessError> {
        self.ledger.settle(request_id, actual_micros).await?;
        Ok(())
    }
    pub async fn settle_in(
        &self,
        tx: &sea_orm::DatabaseTransaction,
        request_id: &str,
        actual_micros: i64,
    ) -> Result<(), AccessError> {
        self.ledger.settle_in(tx, request_id, actual_micros).await?;
        Ok(())
    }
}
