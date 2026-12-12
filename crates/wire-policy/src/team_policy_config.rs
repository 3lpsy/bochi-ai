use serde::{Deserialize, Serialize};
use validator::Validate;

/// A team's traffic policy. A `null` limit is unlimited; a field left out takes the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate)]
#[serde(default, deny_unknown_fields)]
pub struct TeamPolicyConfigData {
    #[validate(range(min = 1, max = 1000000))]
    pub rpm: Option<u32>,
    #[validate(range(min = 1, max = 1000000000))]
    pub tpm: Option<u32>,
    #[validate(range(min = 1, max = 10000))]
    pub concurrency: Option<u32>,
    #[validate(range(max = 5))]
    pub retries: u8,
    pub allow_hosted: bool,
    pub guard_credentials: bool,
}
impl Default for TeamPolicyConfigData {
    fn default() -> Self {
        Self {
            rpm: Some(60),
            tpm: Some(50000),
            concurrency: Some(10),
            retries: 1,
            allow_hosted: false,
            guard_credentials: false,
        }
    }
}

impl bochi_ai_wire_meta::RecordFields for TeamPolicyConfigData {}

#[cfg(test)]
mod tests {
    use super::TeamPolicyConfigData;
    use serde_json::json;
    use validator::Validate;

    fn parse(value: serde_json::Value) -> TeamPolicyConfigData {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn null_limits_are_unlimited_and_missing_ones_take_the_default() {
        let policy = parse(json!({"rpm": null, "tpm": 2000}));
        assert_eq!(policy.rpm, None);
        assert_eq!(policy.tpm, Some(2000));
        assert_eq!(policy.concurrency, Some(10));
        assert!(policy.validate().is_ok());
        let unlimited = parse(json!({"rpm": null, "tpm": null, "concurrency": null}));
        assert!(unlimited.validate().is_ok());
        assert_eq!(
            serde_json::to_value(&unlimited).unwrap()["concurrency"],
            json!(null)
        );
    }

    #[test]
    fn a_set_limit_stays_within_its_range() {
        for bad in [
            json!({"rpm": 0}),
            json!({"tpm": 1_000_000_001_u64}),
            json!({"concurrency": 10_001}),
            json!({"retries": 6}),
        ] {
            assert!(parse(bad.clone()).validate().is_err(), "{bad}");
        }
    }
}
