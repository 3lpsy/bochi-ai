use super::windows;
use crate::catalog::Kind;
use serde_json::json;
#[test]
fn independent_windows_and_model_specific_limits_are_preserved() {
    let codex = json!({"rate_limit":{"primary_window":{"used_percent":80,"reset_after_seconds":70},"secondary_window":{"used_percent":100,"reset_at":900}}});
    let ws = windows(Kind::Codex, &codex, 100).unwrap();
    assert_eq!(
        (
            ws[0].reset_at,
            ws[0].remaining_percent,
            ws[1].remaining_percent
        ),
        (170, 20., 0.)
    );
    let claude = json!({"five_hour":{"utilization":20,"resets_at":"2027-01-02T03:04:05Z"},"seven_day_opus":{"utilization":100,"resets_at":"2027-01-05T03:04:05Z"}});
    let ws = windows(Kind::Claude, &claude, 100).unwrap();
    assert_eq!(ws[1].model_family.as_deref(), Some("opus"));
}

#[test]
fn codex_feature_limits_from_both_shapes_apply_only_to_the_matching_model() {
    use bochi_ai_subscription_balancing::{Candidate, choose};
    use bochi_ai_wire_pools::SubscriptionPoolConfigData;
    let mut payload = json!({"rate_limit":{"primary_window":{"used_percent":8,"reset_at":801}},"code_review_rate_limit":{"allowed":false}});
    for extra in [
        json!([{"limit_name":"GPT-5.3-Codex-Spark","metered_feature":"codex_bengalfox","rate_limit":{"primary_window":{"used_percent":"100","reset_after_seconds":"800"}}}]),
        json!({"GPT-5.3-Codex-Spark":{"primary":{"used_percent":100,"reset_at":900}}}),
    ] {
        payload["additional_rate_limits"] = extra;
        let observed = windows(Kind::Codex, &payload, 100).unwrap();
        let pool: SubscriptionPoolConfigData = serde_json::from_value(
            json!({"provider":"codex","plan":"plus","members":[{"account":"a","weight":1}]}),
        )
        .unwrap();
        let c = Candidate {
            account: "a".into(),
            unavailable: None,
            checked_at: Some(100),
            windows: observed,
        };
        let rows = std::slice::from_ref(&c);
        assert_eq!(
            choose(&pool, rows, "gpt-5.3-codex-spark", 100, 0, None).account,
            None
        );
        assert_eq!(
            choose(&pool, rows, "code-review", 100, 0, None).account,
            None
        );
        assert_eq!(
            choose(&pool, rows, "gpt-5.3-codex", 100, 0, None)
                .account
                .as_deref(),
            Some("a")
        );
    }
}
