use super::labels::{id_problem, stale_from_name, stale_name, strategy_from_name, strategy_name};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::parse_count;
use bochi_ai_wire_pools::{PoolMemberData, PoolStrategy, SubscriptionPoolConfigData};
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};

/// One member row as typed: the account and its weight as text.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MemberDraft {
    pub account: String,
    pub weight: String,
}

/// What the operator typed on the pool form, before it becomes a record.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PoolDraft {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub plan: String,
    pub members: Vec<MemberDraft>,
    pub strategy: String,
    pub reserve: String,
    pub freshness_minutes: String,
    pub stale: String,
    pub affinity: bool,
    pub fallback: String,
}

impl PoolDraft {
    pub(crate) fn blank() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            provider: String::new(),
            plan: String::new(),
            members: Vec::new(),
            strategy: "earliest_reset".into(),
            reserve: "5".into(),
            freshness_minutes: "30".into(),
            stale: "exclude".into(),
            affinity: true,
            fallback: String::new(),
        }
    }

    pub(crate) fn from_pool(id: &str, pool: &SubscriptionPoolConfigData) -> Self {
        Self {
            id: id.into(),
            name: pool.name.clone().unwrap_or_default(),
            provider: pool.provider.clone(),
            plan: pool.plan.name().into(),
            members: pool
                .members
                .iter()
                .map(|m| MemberDraft {
                    account: m.account.clone(),
                    weight: m.weight.to_string(),
                })
                .collect(),
            strategy: strategy_name(pool.strategy).into(),
            reserve: pool.reserve_percent.to_string(),
            freshness_minutes: pool.max_age_seconds.div_ceil(60).to_string(),
            stale: stale_name(pool.stale).into(),
            affinity: pool.affinity,
            fallback: pool.fallback.clone().unwrap_or_default(),
        }
    }

    /// Moves member `index` by `step` places; out-of-range moves do nothing.
    pub(crate) fn shift(&mut self, index: usize, step: isize) {
        if index >= self.members.len() {
            return;
        }
        let target = index
            .checked_add_signed(step)
            .filter(|t| *t < self.members.len());
        if let Some(target) = target {
            self.members.swap(index, target);
        }
    }

    /// Checks every field against the provider's kind and names each problem by wire field.
    pub(crate) fn check(
        &self,
        editing: bool,
        kind: Option<ProviderKind>,
    ) -> Result<(String, SubscriptionPoolConfigData), FieldErrors> {
        let mut errors = FieldErrors::default();
        if !editing && let Some(problem) = id_problem(self.id.trim()) {
            errors.insert("id", problem);
        }
        let name = self.name.trim();
        if name.len() > 128 || name.chars().any(char::is_control) {
            errors.insert("name", "Use up to 128 characters on one line.");
        }
        if self.provider.is_empty() {
            errors.insert(
                "provider",
                "Choose the subscription provider whose accounts this pool shares.",
            );
        }
        let plan = SubscriptionPlan::from_name(&self.plan);
        match (plan, kind) {
            (None, _) => errors.insert("plan", "Choose the plan the member accounts are on."),
            (Some(plan), Some(kind)) if !plan.is_offered_by(kind) => {
                errors.insert("plan", "This provider does not sell that plan.")
            }
            _ => {}
        }
        let strategy = strategy_from_name(&self.strategy).unwrap_or_default();
        let weighted = strategy == PoolStrategy::WeightedRoundRobin;
        let mut members = Vec::with_capacity(self.members.len());
        for member in &self.members {
            match member.weight.trim().parse::<u16>() {
                Ok(weight @ 1..=100) => members.push(PoolMemberData {
                    account: member.account.clone(),
                    weight,
                }),
                // Weight inputs are disabled for non-weighted strategies; normalize to 1.
                _ if !weighted => members.push(PoolMemberData {
                    account: member.account.clone(),
                    weight: 1,
                }),
                _ => errors.insert("members", "Give every member a weight from 1 to 100."),
            }
        }
        if members.len() > 128 {
            errors.insert("members", "A pool holds up to 128 accounts.");
        }
        let reserve = parse_count(&self.reserve)
            .filter(|r| *r <= 100)
            .and_then(|r| u8::try_from(r).ok());
        if reserve.is_none() {
            errors.insert("reserve_percent", "Enter a whole percent from 0 to 100.");
        }
        let minutes = parse_count(&self.freshness_minutes)
            .filter(|m| (1..=1440).contains(m))
            .and_then(|m| u32::try_from(m).ok());
        if minutes.is_none() {
            errors.insert("max_age_seconds", "Enter whole minutes from 1 to 1440.");
        }
        let fallback = self.fallback.trim();
        if !fallback.is_empty() && !bochi_ai_wire_meta::is_catalog_id(fallback) {
            errors.insert("fallback", "Choose a metered provider.");
        }
        let (Some(plan), Some(reserve), Some(minutes)) = (plan, reserve, minutes) else {
            return Err(errors);
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        let some = |text: &str| Some(text.to_owned()).filter(|t| !t.is_empty());
        Ok((
            self.id.trim().to_owned(),
            SubscriptionPoolConfigData {
                name: some(name),
                provider: self.provider.clone(),
                plan,
                members,
                strategy,
                reserve_percent: reserve,
                stale: stale_from_name(&self.stale).unwrap_or_default(),
                affinity: self.affinity,
                fallback: some(fallback),
                // The gateway's floor is a minute, so whole minutes always fit its range.
                max_age_seconds: minutes * 60,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{MemberDraft, PoolDraft};
    use bochi_ai_wire_pools::PoolStrategy;
    use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};

    fn filled() -> PoolDraft {
        let mut draft = PoolDraft::blank();
        draft.id = "claude-max".into();
        draft.provider = "claude".into();
        draft.plan = "max_20x".into();
        draft.strategy = "weighted_round_robin".into();
        draft.members = ["work", "home"]
            .map(|a| MemberDraft {
                account: a.into(),
                weight: "2".into(),
            })
            .to_vec();
        draft
    }

    #[test]
    fn a_filled_draft_becomes_a_pool_in_seconds_and_order() {
        let mut draft = filled();
        draft.shift(1, -1);
        draft.shift(0, -1);
        let (id, pool) = draft.check(false, Some(ProviderKind::Claude)).ok().unwrap();
        assert_eq!(id, "claude-max");
        assert_eq!(pool.plan, SubscriptionPlan::Max20x);
        assert_eq!(pool.strategy, PoolStrategy::WeightedRoundRobin);
        assert_eq!(pool.max_age_seconds, 1800);
        assert_eq!(pool.members[0].account, "home");
        assert_eq!(pool.fallback, None);
        let round = PoolDraft::from_pool("claude-max", &pool);
        assert_eq!(round.freshness_minutes, "30");
        assert_eq!(round.members[0].account, "home");
    }

    #[test]
    fn each_bad_field_is_named() {
        let mut draft = filled();
        draft.id = "new".into();
        draft.plan = "plus".into();
        draft.members[1].weight = "0".into();
        draft.reserve = "120".into();
        draft.freshness_minutes = "0".into();
        let errors = draft
            .check(false, Some(ProviderKind::Claude))
            .err()
            .unwrap();
        for field in [
            "id",
            "plan",
            "members",
            "reserve_percent",
            "max_age_seconds",
        ] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        let blank = PoolDraft::blank().check(false, None).err().unwrap();
        assert!(blank.get("provider").is_some() && blank.get("plan").is_some());
    }

    #[test]
    fn non_weighted_strategy_skips_weight_validation_and_normalizes_invalid_weights() {
        let mut draft = filled();
        draft.strategy = "earliest_reset".into();
        draft.members[1].weight = "0".into();
        let (_, pool) = draft.check(false, Some(ProviderKind::Claude)).unwrap();
        assert_eq!(pool.members[0].weight, 2);
        assert_eq!(pool.members[1].weight, 1);
    }
}
