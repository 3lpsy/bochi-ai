use bochi_ai_wire_meta::deserialize_present;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyFields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_alias: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_budget: Option<Option<f64>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub user_id: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<bool>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub budget_id: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires: Option<Option<DateTime<Utc>>>,
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patches_keep_the_difference_between_absent_and_cleared_fields() {
        for patch in [
            json!({}),
            json!({"key_alias": "nightly"}),
            json!({"user_id": null, "max_budget": null, "budget_id": null, "expires": null}),
        ] {
            let edit: VirtualKeyFields = serde_json::from_value(patch.clone()).unwrap();
            assert_eq!(serde_json::to_value(edit).unwrap(), patch);
        }
    }
    #[test]
    fn create_and_update_preserve_flattened_key_fields() {
        let body = json!({"key":"vk-one","key_alias":"nightly","budget_id":null});
        let create: crate::VirtualKeyGenerateData = serde_json::from_value(body.clone()).unwrap();
        let update: crate::VirtualKeyUpdateData = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(serde_json::to_value(create).unwrap(), body);
        assert_eq!(serde_json::to_value(update).unwrap(), body);
        for missing in [json!({}), json!({"key":null})] {
            assert!(
                serde_json::from_value::<crate::VirtualKeyGenerateData>(missing.clone()).is_ok()
            );
            assert!(serde_json::from_value::<crate::VirtualKeyUpdateData>(missing).is_err());
        }
        let unknown = json!({"key":"vk-one","unknown":true});
        assert!(serde_json::from_value::<crate::VirtualKeyUpdateData>(unknown).is_err());
    }
}
