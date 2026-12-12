use crate::{
    ProviderConnectionTestData, ProviderCredentialUpdateResultData, ProviderStoreData,
    ProviderUpdateData,
};
use serde_json::{from_value, json};
use validator::Validate;
#[test]
fn provider_actions_decode_only_their_own_success_status() {
    let connected = json!({"status":"connected"});
    let configured = json!({"status":"configured"});
    assert!(from_value::<ProviderConnectionTestData>(connected.clone()).is_ok());
    assert!(from_value::<ProviderConnectionTestData>(configured.clone()).is_err());
    assert!(from_value::<ProviderCredentialUpdateResultData>(connected).is_err());
    assert!(from_value::<ProviderCredentialUpdateResultData>(configured).is_ok());
}
#[test]
fn both_mutations_validate_nested_configuration() {
    let fields = json!({"kind":"compatible","base_url":"http://example.test"});
    let store: ProviderStoreData = from_value(json!({"id":"one","data":fields})).unwrap();
    let update: ProviderUpdateData = from_value(json!({"version":1,"data":fields})).unwrap();
    assert!(store.validate().unwrap_err().errors().contains_key("data"));
    assert!(update.validate().unwrap_err().errors().contains_key("data"));
}
#[test]
fn plan_names_match_the_wire_and_each_kind_sells_its_own_plans() {
    use crate::{ProviderKind, SubscriptionPlan};
    for name in SubscriptionPlan::NAMES {
        let plan = SubscriptionPlan::from_name(name).unwrap();
        assert_eq!(plan.name(), *name);
        assert_eq!(serde_json::to_value(plan).unwrap(), json!(name));
    }
    assert!(SubscriptionPlan::Max20x.is_offered_by(ProviderKind::Claude));
    assert!(!SubscriptionPlan::Max20x.is_offered_by(ProviderKind::Codex));
    assert!(SubscriptionPlan::Pro.is_offered_by(ProviderKind::Codex));
    assert!(SubscriptionPlan::Ultra.is_offered_by(ProviderKind::Antigravity));
    assert!(!SubscriptionPlan::Ultra.is_offered_by(ProviderKind::Claude));
    assert!(SubscriptionPlan::offered_by(ProviderKind::Compatible).is_empty());
}
