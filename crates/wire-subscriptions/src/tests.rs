use crate::SubscriptionStatusData;
use serde_json::json;

#[test]
fn status_round_trips_complete_and_unavailable_accounts() {
    let unavailable = json!({"id":"personal","windows":[],"needs_sign_in":true,"has_credential":false,"last_error":"provider unavailable"});
    let status: SubscriptionStatusData = serde_json::from_value(unavailable.clone()).unwrap();
    assert!(status.health.is_none());
    assert!(status.is_signin_required());
    assert_eq!(serde_json::to_value(status).unwrap(), unavailable);

    let connected = json!({"id":"personal","windows":[],"needs_sign_in":false,"has_credential":true,"last_error":null,
        "expires_at":null,"checked_at":null,"cooldown_until":0,"refresh_alert":false,"expiry_warning":false});
    let status: SubscriptionStatusData = serde_json::from_value(connected.clone()).unwrap();
    assert!(status.health.is_some());
    assert!(!status.is_signin_required());
    assert_eq!(serde_json::to_value(status).unwrap(), connected);
}

#[test]
fn connect_names_one_target_and_reports_each_state_by_tag() {
    use crate::{SubscriptionConnectStartData, SubscriptionConnectStatusData};
    use validator::Validate;
    let ok = |v| {
        serde_json::from_value::<SubscriptionConnectStartData>(v)
            .unwrap()
            .validate()
            .is_ok()
    };
    assert!(ok(json!({"kind":"claude","plan":"max_20x"})));
    assert!(ok(json!({"provider":"claude"})));
    assert!(!ok(json!({"kind":"compatible"})));
    assert!(!ok(json!({"provider":"claude","kind":"claude"})));
    assert!(!ok(json!({})));
    assert!(ok(json!({"account":"claude-a"})));
    assert!(!ok(json!({"kind":"claude","account":"claude-a"})));
    let done = json!({"status":"connected","account":"claude-a","provider":"claude","created":true,"email":"a@example.test",
        "plan":"max_5x","plan_source":"detected","expires_at":null});
    let status: SubscriptionConnectStatusData = serde_json::from_value(done.clone()).unwrap();
    assert_eq!(serde_json::to_value(status).unwrap(), done);
    assert!(
        serde_json::from_value::<SubscriptionConnectStatusData>(json!({"status":"expired"}))
            .is_ok()
    );
}

#[test]
fn pool_moves_omit_what_did_not_happen_and_a_missing_pool_counts_as_a_move() {
    use crate::PoolMovesData;
    let none = PoolMovesData::default();
    assert!(none.is_empty());
    assert_eq!(
        serde_json::to_value(&none).unwrap(),
        json!({"left_pools":[],"joined_pool":null,"stranded_models":[]})
    );
    let moved: PoolMovesData =
        serde_json::from_value(json!({"fallback_models":["sonnet"],"missing_pool":true})).unwrap();
    assert!(!moved.is_empty() && moved.stranded_models.is_empty());
    let only_missing = PoolMovesData {
        missing_pool: true,
        ..PoolMovesData::default()
    };
    assert!(!only_missing.is_empty());
}
