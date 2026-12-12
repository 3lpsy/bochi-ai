use super::{BandDraft, ModelDraft, ModelLink};
use crate::target::TargetKind;
use bochi_ai_wire_models::{LongContextPriceData, ModelCapability, ModelPresetData};
use bochi_ai_wire_providers::ProviderKind;

fn preset() -> ModelPresetData {
    ModelPresetData {
        id: "claude-opus-5-5".into(),
        name: "Claude Opus 5.5".into(),
        vendor: "Anthropic".into(),
        upstream_model: "claude-opus-5-5".into(),
        provider_kinds: vec![ProviderKind::Claude],
        max_input_tokens: 1_000_000,
        max_output_tokens: 128_000,
        timeout_seconds: 1_800,
        input_micros_per_million: 4_000_000,
        output_micros_per_million: 20_000_000,
        cached_input_micros_per_million: Some(200_000),
        long_context: Some(LongContextPriceData {
            threshold_tokens: 200_000,
            input_micros_per_million: 8_000_000,
            output_micros_per_million: 30_000_000,
            cached_input_micros_per_million: None,
        }),
        capabilities: vec![ModelCapability::Vision, ModelCapability::Tools],
        source: "test".into(),
        source_url: "https://vendor.example/models".into(),
        routes: vec!["claude".into()],
        verified_at: "2026-12-05".into(),
        note: None,
    }
}

#[test]
fn a_blank_draft_names_each_missing_field() {
    let mut draft = ModelDraft::blank();
    draft.input = "four".into();
    let errors = draft.check().err().unwrap();
    for field in [
        "id",
        "target",
        "upstream_model",
        "max_output_tokens",
        "input_micros_per_million",
    ] {
        assert!(errors.get(field).is_some(), "{field}");
    }
}

#[test]
fn a_preset_keeps_its_prices_on_a_provider_and_on_a_pool() {
    let mut draft = ModelDraft::blank();
    draft.apply_preset(&preset());
    draft.target_id = "anthropic".into();
    assert_eq!(
        (draft.input.as_str(), draft.cached.as_str()),
        ("4.00", "0.20")
    );
    let (id, model) = draft.check().unwrap();
    assert_eq!(id, "claude-opus-5-5");
    assert_eq!(model.target, "provider:anthropic");
    assert_eq!(model.input_micros_per_million, 4_000_000);
    assert_eq!(model.cached_input_micros_per_million, Some(200_000));
    assert_eq!(model.max_output_tokens, 128_000);

    draft.target_kind = TargetKind::Pool;
    draft.target_id = "claude-max".into();
    draft.resource_team = "team-a".into();
    // The plan covers pool traffic, but a metered fallback bills at these prices; pools drop resource_team.
    let (_, pooled) = draft.check().unwrap();
    assert_eq!(pooled.target, "pool:claude-max");
    assert_eq!(pooled.resource_team, None);
    assert_eq!(
        (
            pooled.input_micros_per_million,
            pooled.output_micros_per_million
        ),
        (4_000_000, 20_000_000)
    );
    assert_eq!(pooled.cached_input_micros_per_million, Some(200_000));
}

#[test]
fn limits_and_cached_price_are_checked_against_each_other() {
    let mut draft = ModelDraft::blank();
    draft.apply_preset(&preset());
    draft.target_id = "anthropic".into();
    draft.max_input = "8,192".into();
    draft.cached = "9".into();
    let errors = draft.check().err().unwrap();
    assert!(errors.get("max_output_tokens").is_some());
    assert!(errors.get("cached_input_micros_per_million").is_some());
    let (_, model) = ModelDraft::from_model("m", &{
        draft.max_input = "1000000".into();
        draft.cached = String::new();
        draft.check().unwrap().1
    })
    .check()
    .unwrap();
    assert_eq!(model.cached_input_micros_per_million, None);
}

#[test]
fn a_provider_link_fills_target_upstream_and_limits_and_ignores_junk() {
    let mut draft = ModelDraft::blank();
    draft.apply_link(&ModelLink {
        target: Some("provider:openai"),
        upstream: Some("gpt-6.2-sol"),
        max_input: Some("922000"),
        max_output: Some("0"),
    });
    assert_eq!(
        (draft.target_kind, draft.target_id.as_str()),
        (TargetKind::Provider, "openai")
    );
    assert_eq!(
        (draft.alias.as_str(), draft.upstream.as_str()),
        ("gpt-6.2-sol", "gpt-6.2-sol")
    );
    assert_eq!(
        (draft.max_input.as_str(), draft.max_output.as_str()),
        ("922,000", "")
    );
    let mut other = ModelDraft::blank();
    other.apply_link(&ModelLink {
        target: Some("team:x"),
        ..Default::default()
    });
    assert!(other.target_id.is_empty());
}

#[test]
fn a_band_can_be_added_changed_and_must_not_undercut_the_base() {
    let mut draft = ModelDraft::blank();
    draft.apply_preset(&preset());
    draft.target_id = "anthropic".into();
    assert_eq!(draft.check().unwrap().1.long_context, preset().long_context);
    draft.input = "9.00".into();
    assert!(
        draft
            .check()
            .err()
            .unwrap()
            .get("long_context_input")
            .is_some()
    );

    // A blank model gets a band of its own; the threshold must sit below the context window.
    let mut blank = ModelDraft::blank();
    blank.alias = "local".into();
    blank.target_id = "llama".into();
    blank.upstream = "local".into();
    blank.max_output = "1000".into();
    blank.input = "1".into();
    blank.output = "2".into();
    blank.long_context = Some(BandDraft {
        threshold: "200K".into(),
        input: "2".into(),
        output: "4".into(),
        cached: String::new(),
    });
    let errors = blank.check().err().unwrap();
    assert!(errors.get("long_context_threshold").is_some());
    blank.long_context.as_mut().unwrap().threshold = "64K".into();
    let band = blank.check().unwrap().1.long_context.unwrap();
    assert_eq!(
        (band.threshold_tokens, band.output_micros_per_million),
        (64_000, 4_000_000)
    );
}
