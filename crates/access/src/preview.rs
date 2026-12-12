use crate::{Access, AccessError, budget, key_ops, team::Team, validation};
use bochi_ai_accounting::Meter;
use bochi_ai_wire_keys::VirtualKeyData;
use bochi_ai_wire_usage::BudgetPreviewData;
use sea_orm::TransactionTrait;

impl Access {
    pub async fn preview_budget(
        &self,
        key_reference: &str,
        estimated_micros: i64,
    ) -> Result<BudgetPreviewData, AccessError> {
        if estimated_micros < 0 {
            return Err(AccessError::Invalid("estimated charge"));
        }
        let tx = self.store.db().begin().await?;
        let id = key_ops::resolve(self, &tx, key_reference).await?;
        let key: VirtualKeyData = validation::decode(
            self.store
                .get_in(&tx, "keys", &id)
                .await?
                .ok_or(AccessError::Missing)?
                .data,
        )?;
        let team: Team = validation::decode(
            self.store
                .get_in(&tx, "teams", &key.team_id)
                .await?
                .ok_or(AccessError::Missing)?
                .data,
        )?;
        self.ensure_owner(&tx, &key).await?;
        crate::key::grants(&key, &team)?;
        let [key_cap, team_cap] = budget::limits(self, &tx, &key, &team).await?;
        let k = self.ledger.meter_in(&tx, "key", &id).await?;
        let t = self.ledger.meter_in(&tx, "team", &key.team_id).await?;
        let fits = |m: &Meter, limit: Option<i64>| {
            m.spent
                .checked_add(m.held)
                .and_then(|n| n.checked_add(estimated_micros))
                .is_some_and(|total| limit.is_none_or(|cap| total <= cap))
        };
        let allowed = fits(&k, key_cap.hard) && fits(&t, team_cap.hard);

        let result = BudgetPreviewData {
            allowed,
            key_spent_micros: k.spent,
            key_held_micros: k.held,
            team_spent_micros: t.spent,
            team_held_micros: t.held,
            key_limit_micros: key_cap.hard,
            team_limit_micros: team_cap.hard,
        };
        tx.commit().await?;
        Ok(result)
    }
}
