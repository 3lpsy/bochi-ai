use super::{
    listing,
    standing::{Standing, operation_path, project, standing},
};
use crate::SubscriptionError;
use serde_json::json;

#[test]
fn a_paid_tier_outranks_the_current_one_and_placeholder_projects_do_not_count() {
    let paid = json!({"cloudaicompanionProject":{"id":"ada-lab-4821"},
        "currentTier":{"id":"free-tier"},"paidTier":{"id":"g1-pro-tier"}});
    assert_eq!(
        standing(&paid).unwrap(),
        Standing {
            project: Some("ada-lab-4821".into()),
            tier: Some("g1-pro-tier".into())
        }
    );
    let fresh = json!({"cloudaicompanionProject":"default-cli-project",
        "allowedTiers":[{"id":"standard-tier"},{"id":"free-tier","isDefault":true}]});
    assert_eq!(
        standing(&fresh).unwrap(),
        Standing {
            project: None,
            tier: Some("free-tier".into())
        }
    );
    assert_eq!(project(&json!({"cloudaicompanionProject":"UPPER"})), None);
}

#[test]
fn an_account_ineligible_for_its_own_tier_is_refused_but_not_for_another() {
    let other = json!({"currentTier":{"id":"free-tier"},
        "ineligibleTiers":[{"tierId":"standard-tier","reasonCode":"DASHER_USER"}]});
    assert!(standing(&other).is_ok());
    let own = json!({"currentTier":{"id":"free-tier"},
        "ineligibleTiers":[{"tierId":"free-tier","reasonCode":"UNSUPPORTED_CLIENT"}]});
    assert!(matches!(standing(&own), Err(SubscriptionError::Invalid(_))));
    let none = json!({"ineligibleTiers":[{"reasonCode":"UNSUPPORTED_LOCATION"}]});
    assert!(standing(&none).is_err());
}

#[test]
fn only_a_plain_operation_name_is_polled() {
    assert_eq!(
        operation_path(&json!({"name":"operations/abc-1"})).as_deref(),
        Some("/v1internal/operations/abc-1")
    );
    for name in ["/etc/passwd", "operations/../x", "a?b=c", ""] {
        assert_eq!(operation_path(&json!({"name":name})), None, "{name}");
    }
}

#[test]
fn the_model_map_becomes_a_listing_without_models_the_account_cannot_use() {
    let body = json!({"models":{
        "gemini-x":{"displayName":"Gemini X","maxTokens":1000,"maxOutputTokens":100},
        "hidden":{"disabled":true},
        "unauthorized":{"authorized":false}}});
    let data = listing(&body).unwrap();
    assert_eq!(data["data"].as_array().unwrap().len(), 1);
    assert_eq!(data["data"][0]["max_tokens"], 100);
    assert_eq!(listing(&json!({"error":{}})), None);
}
