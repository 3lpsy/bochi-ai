use super::{Standing, candidates, is_fallback_provider};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_models::{ModelDeploymentConfigData, ModelPresetData};
use bochi_ai_wire_providers::{ProviderAuth, ProviderConfigData, ProviderKind, ProviderModelData};
use serde_json::json;
use std::collections::HashSet;

fn listed(id: &str, limits: Option<(u32, u32)>) -> ProviderModelData {
    ProviderModelData {
        id: id.into(),
        display_name: None,
        max_input_tokens: limits.map(|l| l.0),
        max_output_tokens: limits.map(|l| l.1),
    }
}

fn model(id: &str, target: &str, input: i64) -> RecordData<ModelDeploymentConfigData> {
    RecordData {
        id: id.into(),
        incarnation: "i".into(),
        version: 1,
        data: serde_json::from_value(json!({"target":target,"upstream_model":id,
            "max_output_tokens":10,"input_micros_per_million":input,"enabled":true}))
        .unwrap(),
    }
}

fn preset(id: &str) -> ModelPresetData {
    serde_json::from_value(
        json!({"id":id,"name":"GPT A","vendor":"OpenAI","upstream_model":id,
        "provider_kinds":["codex"],"max_input_tokens":900,"max_output_tokens":100,
        "timeout_seconds":60,"input_micros_per_million":2,"output_micros_per_million":8,
        "source":"s","source_url":"https://vendor.example","verified_at":"2026-12-05"}),
    )
    .unwrap()
}

#[test]
fn presets_carry_prices_and_the_smaller_limits_and_listings_need_both() {
    let listing = [listed("gpt-a", Some((272, 128))), listed("gpt-b", None)];
    let found = candidates(
        ProviderKind::Codex,
        &listing,
        &[preset("gpt-a")],
        &[],
        ("codex-pro", "pro"),
    );
    let (a, b) = (&found[0], &found[1]);
    assert_eq!(a.limits, Some((272, 100)));
    let created = a.model("codex-pro", "gpt-a").unwrap().data;
    assert_eq!(
        (
            created.input_micros_per_million,
            created.output_micros_per_million
        ),
        (2, 8)
    );
    assert!(a.is_ready(true));
    assert!(b.limits.is_none() && !b.is_ready(false));
}

#[test]
fn existing_models_say_where_they_route_and_a_fallback_needs_prices() {
    let listing = [
        listed("gpt-b", Some((50, 10))),
        listed("gpt-c", Some((50, 10))),
    ];
    let models = [
        model("gpt-a", "provider:openai", 0),
        model("gpt-b", "pool:codex-pro", 0),
        model("gpt-c", "provider:openai", 0),
        model("gpt-d", "pool:codex-plus", 0),
        model("gpt-d-pro", "pool:codex-pro", 0),
    ];
    let presets = [preset("gpt-a"), preset("gpt-d")];
    let found = candidates(
        ProviderKind::Codex,
        &listing,
        &presets,
        &models,
        ("codex-pro", "pro"),
    );
    let by = |id: &str| found.iter().find(|c| c.id == id).unwrap();
    assert_eq!(
        by("gpt-a").standing("codex-pro"),
        Standing::Elsewhere("provider:openai".into())
    );
    assert_eq!(
        by("gpt-b").standing("codex-pro"),
        Standing::OnPool("gpt-b".into())
    );
    // A second plan's copy counts as on this pool.
    assert_eq!(
        by("gpt-d").standing("codex-pro"),
        Standing::OnPool("gpt-d-pro".into())
    );
    // The preset prices a $0 model's fallback; a listing-only one or ineligible provider gets no offer.
    let eligible = HashSet::from(["openai".to_owned()]);
    let empty = HashSet::new();
    assert_eq!(
        by("gpt-a").fallback(None, &eligible).as_deref(),
        Some("openai")
    );
    assert_eq!(by("gpt-a").fallback(None, &empty), None);
    assert_eq!(by("gpt-a").fallback(Some("other"), &eligible), None);
    assert_eq!(by("gpt-c").fallback(None, &eligible), None);
}

#[test]
fn fallback_eligibility_requires_metered_compatible_provider_with_auth() {
    let mut provider: ProviderConfigData = serde_json::from_value(json!({
        "kind": "compatible",
        "metered": true,
        "auth": "bearer",
    }))
    .unwrap();
    assert!(is_fallback_provider(&provider));
    provider.auth = ProviderAuth::None;
    assert!(!is_fallback_provider(&provider));
    provider.auth = ProviderAuth::Bearer;
    provider.metered = false;
    assert!(!is_fallback_provider(&provider));
    provider.metered = true;
    provider.kind = ProviderKind::Codex;
    assert!(!is_fallback_provider(&provider));
}
