use crate::presets;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_providers::ProviderKind;
use std::collections::HashSet;
use validator::Validate;

// Each preset must be storable as a model as-is, within the model contract's ranges.
#[test]
fn every_preset_parses_cites_a_source_and_fits_the_model_contract() {
    let all = presets().unwrap();
    let catalog = bochi_ai_provider_catalog::entries();
    let mut ids = HashSet::new();
    for p in all {
        assert!(ids.insert(&p.id), "duplicate {}", p.id);
        assert!(
            !p.source.trim().is_empty() && !p.verified_at.is_empty(),
            "{}",
            p.id
        );
        assert!(p.source_url.starts_with("https://"), "{}", p.id);
        // Each suggested route is a catalog entry of a kind that serves the model.
        assert!(!p.routes.is_empty(), "{}", p.id);
        for route in &p.routes {
            let entry = catalog.iter().find(|e| e.id == *route);
            assert!(
                entry.is_some_and(|e| p.provider_kinds.contains(&e.kind)),
                "{} {route}",
                p.id
            );
        }
        assert!(!p.provider_kinds.is_empty(), "{}", p.id);
        let model = ModelDeploymentConfigData {
            target: "provider:test".into(),
            upstream_model: p.upstream_model.clone(),
            input_micros_per_million: p.input_micros_per_million,
            output_micros_per_million: p.output_micros_per_million,
            cached_input_micros_per_million: p.cached_input_micros_per_million,
            long_context: p.long_context,
            request_micros: 0,
            max_input_tokens: p.max_input_tokens,
            max_output_tokens: p.max_output_tokens,
            timeout_seconds: p.timeout_seconds,
            full_request_logging: None,
            full_request_archive_days: None,
            full_request_prune_days: None,
            enabled: true,
            resource_team: None,
            capabilities: p.capabilities.clone(),
        };
        assert!(model.validate().is_ok(), "{}", p.id);
        assert!(
            p.long_context
                .is_none_or(|band| band.threshold_tokens < p.max_input_tokens),
            "{}",
            p.id
        );
    }
    // The tiered vendors carry their long-context band.
    for id in [
        "claude-haiku-5-5",
        "gpt-6.2-astra",
        "gpt-6.2-sol",
        "gpt-6-luna",
    ] {
        let p = all.iter().find(|p| p.id == id).unwrap();
        assert!(p.long_context.is_some(), "{id}");
    }
    for id in [
        "claude-fable-5-2",
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-haiku-5-5",
    ] {
        let p = all.iter().find(|p| p.id == id).unwrap();
        assert!(p.provider_kinds.contains(&ProviderKind::Claude));
    }
}
