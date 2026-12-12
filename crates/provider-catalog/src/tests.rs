use crate::{entries, oauth_client};
use bochi_ai_wire_providers::{ProviderAuthStyle, ProviderKind};
use std::collections::HashSet;

#[test]
fn subscription_tiles_carry_sign_in_and_plans_and_api_tiles_do_not() {
    let all = entries();
    let mut ids = HashSet::new();
    for e in &all {
        assert!(ids.insert(e.id.clone()), "duplicate {}", e.id);
        let subscription = e.auth_style == ProviderAuthStyle::Subscription;
        assert_eq!(subscription, e.sign_in.is_some(), "{}", e.id);
        assert_eq!(subscription, !e.plans.is_empty(), "{}", e.id);
        assert_eq!(subscription, oauth_client(e.kind).is_some(), "{}", e.id);
        assert!(
            e.base_url
                .as_deref()
                .is_none_or(|u| u.starts_with("https://"))
        );
    }
    assert!(oauth_client(ProviderKind::Compatible).is_none());
}

#[test]
fn codex_models_carry_chatgpt_limits_and_zai_lists_no_models() {
    let codex = crate::built_in_models(ProviderKind::Codex);
    assert_eq!(codex.len(), 11);
    for m in &codex {
        let (input, output) = (m.max_input_tokens.unwrap(), m.max_output_tokens.unwrap());
        assert!(output <= input && input <= 500_000, "{}", m.id);
    }
    assert_eq!(
        crate::unlisted_entry("https://api.z.ai/api/paas/v4/"),
        Some("zai")
    );
    assert_eq!(crate::unlisted_entry("https://api.openai.com/v1"), None);
}

#[test]
fn antigravity_warns_before_sign_in_and_offers_no_file_import() {
    let all = entries();
    let tile = all
        .iter()
        .find(|e| e.kind == ProviderKind::Antigravity)
        .unwrap();
    let sign_in = tile.sign_in.as_ref().unwrap();
    assert!(
        sign_in
            .caution
            .as_deref()
            .is_some_and(|c| c.contains("terms"))
    );
    assert_eq!(sign_in.credential_file, None);
    assert!(
        all.iter()
            .filter(|e| e.kind != ProviderKind::Antigravity)
            .all(|e| { e.sign_in.as_ref().is_none_or(|s| s.caution.is_none()) })
    );
    assert!(
        oauth_client(ProviderKind::Antigravity)
            .unwrap()
            .client_secret
            .is_some()
    );
    assert!(!crate::built_in_models(ProviderKind::Antigravity).is_empty());
}

#[test]
fn zai_is_matched_by_host_on_any_path_and_never_by_a_lookalike() {
    for url in [
        "https://api.z.ai/api/paas/v4",
        "https://api.z.ai/api/coding/paas/v4/",
        "https://API.Z.AI:443/api/anthropic",
        "https://open.bigmodel.cn/api/paas/v4",
    ] {
        assert_eq!(crate::unlisted_entry(url), Some("zai"), "{url}");
    }
    for url in [
        "https://api.z.ai.example.test/api/paas/v4",
        "https://example.test/api.z.ai/api/paas/v4",
        "https://api.z.ai@example.test/v1",
        "https://notapi.z.ai/v1",
        "http://api.z.ai/api/paas/v4",
        "api.z.ai",
        "",
    ] {
        assert_eq!(crate::unlisted_entry(url), None, "{url}");
    }
}

#[test]
fn only_alibaba_carries_a_base_url_template() {
    let with: Vec<_> = entries()
        .into_iter()
        .filter(|e| e.base_url_template.is_some())
        .map(|e| e.id)
        .collect();
    assert_eq!(with, ["alibaba"]);
}
