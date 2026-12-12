use crate::{
    Access, AccessError,
    team::Team,
    validation::{self, decode},
};
use bochi_ai_accounting::Limits;
use bochi_ai_wire_keys::VirtualKeyData;
use sea_orm::DatabaseTransaction;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Budget {
    pub budget_id: String,
    #[serde(default)]
    pub budget_alias: Option<String>,
    pub max_budget: Option<f64>,
    pub soft_budget: Option<f64>,
    #[serde(default)]
    pub archived: bool,
}
pub(crate) fn amount(usd: Option<f64>) -> Result<Option<i64>, AccessError> {
    usd.map(|v| {
        if !v.is_finite() || !(0.0..=1_000_000_000.0).contains(&v) {
            return Err(AccessError::Invalid("budget amount"));
        }
        Ok((v * 1_000_000.0).round() as i64)
    })
    .transpose()
}
impl Budget {
    pub fn validate(&self) -> Result<(), AccessError> {
        validation::id(&self.budget_id)?;
        if let Some(name) = &self.budget_alias {
            validation::label(name)?
        }
        amount(self.max_budget)?;
        amount(self.soft_budget)?;
        if self
            .soft_budget
            .zip(self.max_budget)
            .is_some_and(|(s, h)| s > h)
        {
            return Err(AccessError::Invalid("soft budget"));
        }
        Ok(())
    }
}
pub(crate) async fn limits(
    access: &Access,
    tx: &DatabaseTransaction,
    key: &VirtualKeyData,
    team: &Team,
) -> Result<[Limits; 2], AccessError> {
    let mut limits = [amount(key.max_budget)?, amount(team.max_budget)?].map(|hard| Limits {
        hard,
        ..Default::default()
    });
    for (index, id) in [&key.budget_id, &team.budget_id].into_iter().enumerate() {
        if let Some(id) = id {
            let budget: Budget = decode(
                access
                    .store
                    .get_in(tx, "budgets", id)
                    .await?
                    .ok_or(AccessError::Budget)?
                    .data,
            )?;
            if budget.archived {
                return Err(AccessError::Budget);
            }
            if let Some(cap) = amount(budget.max_budget)? {
                limits[index].hard = Some(limits[index].hard.map_or(cap, |v| v.min(cap)));
            }
            limits[index].soft = amount(budget.soft_budget)?;
            limits[index].budget = Some(id.clone());
        }
    }
    Ok(limits)
}
