use super::{Candidate, choose};
use bochi_ai_wire_pools::{
    PoolMemberData, PoolStrategy, StaleQuotaPolicy, SubscriptionPoolConfigData,
};
use bochi_ai_wire_subscriptions::QuotaWindowData;

fn pool() -> SubscriptionPoolConfigData {
    SubscriptionPoolConfigData {
        name: None,
        provider: "upstream".into(),
        plan: bochi_ai_wire_providers::SubscriptionPlan::Pro,
        members: ["a", "b", "c"]
            .into_iter()
            .map(|id| PoolMemberData {
                account: id.into(),
                weight: if id == "b" { 2 } else { 1 },
            })
            .collect(),
        strategy: PoolStrategy::EarliestReset,
        reserve_percent: 4,
        stale: StaleQuotaPolicy::LastResort,
        affinity: true,
        fallback: None,
        max_age_seconds: 100,
    }
}
fn sample(id: &str, left: f64, reset: i64) -> Candidate {
    Candidate {
        account: id.into(),
        unavailable: None,
        checked_at: Some(10),
        windows: vec![QuotaWindowData {
            label: "daily".into(),
            remaining_percent: left,
            reset_at: reset,
            model_family: None,
        }],
    }
}
#[test]
fn exhausted_week_supersedes_affinity_and_short_window() {
    let mut rows = vec![
        sample("a", 80., 30),
        sample("b", 50., 40),
        sample("c", 75., 60),
    ];
    rows[0].windows.push(QuotaWindowData {
        label: "weekly".into(),
        remaining_percent: 0.,
        reset_at: 100,
        model_family: None,
    });
    let mut p = pool();
    assert_eq!(
        choose(&p, &rows, "m", 20, 0, Some("a")).account.as_deref(),
        Some("b")
    );
    p.strategy = PoolStrategy::MostRemaining;
    assert_eq!(
        choose(&p, &rows, "m", 20, 0, None).account.as_deref(),
        Some("c")
    );
    p.strategy = PoolStrategy::WeightedRoundRobin;
    let picks = (0..6)
        .map(|turn| choose(&p, &rows, "m", 20, turn, None).account.unwrap())
        .collect::<Vec<_>>();
    assert_eq!(picks, ["b", "b", "c", "b", "b", "c"]);
    rows[1].checked_at = None;
    assert_eq!(
        choose(&p, &rows, "m", 20, 0, Some("b")).account.as_deref(),
        Some("c")
    );
}

#[test]
fn model_family_matching_is_case_insensitive() {
    let mut rows = vec![sample("a", 80., 30), sample("b", 50., 40)];
    rows[0].windows.push(QuotaWindowData {
        label: "sonnet-weekly".into(),
        remaining_percent: 0.,
        reset_at: 100,
        model_family: Some("sonnet".into()),
    });
    let p = pool();
    assert_eq!(
        choose(&p, &rows, "CLAUDE-SONNET-4-5", 20, 0, Some("a"))
            .account
            .as_deref(),
        Some("b")
    );
    assert_eq!(
        choose(&p, &rows, "CLAUDE-OPUS-4-5", 20, 0, Some("a"))
            .account
            .as_deref(),
        Some("a")
    );
}
