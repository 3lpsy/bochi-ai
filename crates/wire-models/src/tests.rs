use crate::ModelDeploymentConfigData;
use serde_json::{from_value, json, to_value};
use validator::Validate;

fn model(extra: serde_json::Value) -> ModelDeploymentConfigData {
    let mut v = json!({"target":"provider:local","upstream_model":"m","max_output_tokens":10,
        "enabled":true,"input_micros_per_million":4000000});
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    from_value(v).unwrap()
}

#[test]
fn new_fields_stay_off_the_wire_until_set_and_cached_never_exceeds_input() {
    let plain = to_value(model(json!({}))).unwrap();
    assert!(plain.get("cached_input_micros_per_million").is_none());
    assert!(plain.get("capabilities").is_none());
    assert!(
        model(json!({"cached_input_micros_per_million":200000,"capabilities":["vision","tools"]}))
            .validate()
            .is_ok()
    );
    assert!(
        model(json!({"cached_input_micros_per_million":5000000}))
            .validate()
            .is_err()
    );
    assert!(
        model(json!({"capabilities":["vision","vision"]}))
            .validate()
            .is_err()
    );
}

#[test]
fn a_long_context_band_never_undercuts_the_base_prices() {
    let band = |input: i64, cached: Option<i64>| {
        model(
            json!({"output_micros_per_million":1000000,"long_context":{"threshold_tokens":272000,
            "input_micros_per_million":input,"output_micros_per_million":1500000,
            "cached_input_micros_per_million":cached}}),
        )
    };
    assert!(band(8000000, Some(800000)).validate().is_ok());
    assert!(band(3000000, None).validate().is_err());
    assert!(band(8000000, Some(9000000)).validate().is_err());
    assert!(
        to_value(model(json!({})))
            .unwrap()
            .get("long_context")
            .is_none()
    );
}
