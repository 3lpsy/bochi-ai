use bochi_ai_wire_pools::{PoolStrategy, StaleQuotaPolicy, SubscriptionPoolConfigData};
use bochi_ai_wire_subscriptions::QuotaWindowData;
use std::collections::HashMap;

pub struct Candidate {
    pub account: String,
    pub unavailable: Option<&'static str>,
    pub checked_at: Option<i64>,
    pub windows: Vec<QuotaWindowData>,
}

pub struct Choice {
    pub account: Option<String>,
    pub decisions: Vec<String>,
}

struct Rank<'a> {
    account: &'a str,
    weight: u16,
    stale: bool,
    reset: i64,
    remaining: f64,
}

fn rank<'a>(
    candidate: &'a Candidate,
    weight: u16,
    pool: &SubscriptionPoolConfigData,
    model: &str,
    now: i64,
) -> Result<Rank<'a>, &'static str> {
    if let Some(reason) = candidate.unavailable {
        return Err(reason);
    }
    let mut first_reset = None;
    let mut remaining: Option<f64> = None;
    let mut expired = false;
    let model_lower = model.to_ascii_lowercase();
    for window in candidate.windows.iter().filter(|window| {
        window
            .model_family
            .as_ref()
            .is_none_or(|family| model_lower.contains(&family.to_ascii_lowercase()))
    }) {
        if window.reset_at <= now {
            expired = true;
            continue;
        }
        if window.remaining_percent <= f64::from(pool.reserve_percent) {
            return Err("quota exhausted or at reserve");
        }
        first_reset = Some(first_reset.map_or(window.reset_at, |ts: i64| ts.min(window.reset_at)));
        remaining = Some(remaining.map_or(window.remaining_percent, |value| {
            value.min(window.remaining_percent)
        }));
    }
    let stale = first_reset.is_none()
        || expired
        || candidate
            .checked_at
            .is_none_or(|checked| now.saturating_sub(checked) > i64::from(pool.max_age_seconds));
    if stale && pool.stale == StaleQuotaPolicy::Exclude {
        return Err("no fresh quota");
    }
    Ok(Rank {
        account: &candidate.account,
        weight,
        stale,
        reset: first_reset.unwrap_or(i64::MAX),
        remaining: remaining.unwrap_or(0.0),
    })
}

pub fn is_eligible_member(
    pool: &SubscriptionPoolConfigData,
    candidate: &Candidate,
    model: &str,
    now: i64,
) -> bool {
    pool.members
        .iter()
        .find(|member| member.account == candidate.account)
        .is_some_and(|member| rank(candidate, member.weight, pool, model, now).is_ok())
}

/// Every applicable time window must clear the reserve before affinity or strategy is considered.
pub fn choose(
    pool: &SubscriptionPoolConfigData,
    candidates: &[Candidate],
    model: &str,
    now: i64,
    turn: u64,
    pinned: Option<&str>,
) -> Choice {
    let mut by_account = HashMap::with_capacity(candidates.len());
    for candidate in candidates {
        by_account
            .entry(candidate.account.as_str())
            .or_insert(candidate);
    }
    let mut ranks = Vec::with_capacity(candidates.len());
    let mut decisions = Vec::with_capacity(pool.members.len() + 1);
    for member in &pool.members {
        let result = by_account
            .get(member.account.as_str())
            .ok_or("account missing")
            .and_then(|row| rank(row, member.weight, pool, model, now));
        match result {
            Ok(rank) => ranks.push(rank),
            Err(reason) => decisions.push(format!("{}: {reason}", member.account)),
        }
    }
    if ranks.iter().any(|row| !row.stale) {
        ranks.retain(|row| {
            if row.stale {
                decisions.push(format!("{}: fresh alternatives available", row.account));
            }
            !row.stale
        });
    }
    let sticky = ranks
        .iter()
        .find(|row| pool.affinity && Some(row.account) == pinned);
    let choice = sticky.or_else(|| match pool.strategy {
        PoolStrategy::EarliestReset => ranks.iter().min_by_key(|row| row.reset),
        PoolStrategy::MostRemaining => ranks
            .iter()
            .min_by(|a, b| b.remaining.total_cmp(&a.remaining)),
        PoolStrategy::Priority => ranks.first(),
        PoolStrategy::WeightedRoundRobin => {
            let total: u64 = ranks.iter().map(|row| u64::from(row.weight)).sum();
            let mut cursor = turn.checked_rem(total)?;
            ranks.iter().find(|row| {
                if cursor < u64::from(row.weight) {
                    return true;
                }
                cursor -= u64::from(row.weight);
                false
            })
        }
    });
    if let Some(row) = choice {
        let reason = if sticky.is_some() {
            "session affinity"
        } else {
            match pool.strategy {
                PoolStrategy::EarliestReset => "earliest usable reset",
                PoolStrategy::MostRemaining => "most remaining quota",
                PoolStrategy::WeightedRoundRobin => "weighted round-robin",
                PoolStrategy::Priority => "ordered priority",
            }
        };
        decisions.push(format!("{}: selected by {reason}", row.account));
    }
    Choice {
        account: choice.map(|row| row.account.to_owned()),
        decisions,
    }
}
