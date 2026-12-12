use crate::SubscriptionPoolConfigData;
use serde_json::json;
use validator::Validate;

#[test]
fn pool_validates_each_member_and_rejects_duplicate_accounts() {
    let mut data = json!({"provider":"upstream","plan":"pro","members":[{"account":"one"}]});
    let pool: SubscriptionPoolConfigData = serde_json::from_value(data.clone()).unwrap();
    assert!(pool.validate().is_ok());
    assert_eq!(pool.members[0].weight, 1);
    for invalid in [
        json!([{"account":"one"},{"account":"one"}]),
        json!([{"account":"one","weight":0}]),
        json!([{"account":"pool:one"}]),
    ] {
        data["members"] = invalid;
        let pool: SubscriptionPoolConfigData = serde_json::from_value(data.clone()).unwrap();
        assert!(pool.validate().is_err());
    }
}
