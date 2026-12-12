use super::headers::{is_retryable_status, merge_headers};
use axum::http::HeaderMap;

#[test]
fn merge_headers_deduplicates_anthropic_version_and_merges_beta_flags() {
    let mut caller = HeaderMap::new();
    caller.insert("anthropic-version", "2023-06-01".parse().unwrap());
    caller.append(
        "anthropic-beta",
        "prompt-caching-2024-07-31, oauth-2025-04-20"
            .parse()
            .unwrap(),
    );
    caller.append(
        "anthropic-beta",
        "interleaved-thinking-2025-05-14".parse().unwrap(),
    );

    let merged = merge_headers(
        &caller,
        &[
            ("anthropic-version", "2023-06-01"),
            ("anthropic-beta", "oauth-2025-04-20,claude-code-20250219"),
        ],
    );
    let versions: Vec<_> = merged.get_all("anthropic-version").iter().collect();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0], "2023-06-01");

    let betas: Vec<_> = merged.get_all("anthropic-beta").iter().collect();
    assert_eq!(betas.len(), 1);
    assert_eq!(
        betas[0],
        "prompt-caching-2024-07-31,oauth-2025-04-20,interleaved-thinking-2025-05-14,claude-code-20250219"
    );
}

#[test]
fn retryable_statuses_include_provider_errors_and_overloads() {
    for code in [401, 403, 429, 500, 502, 503, 504, 529] {
        assert!(is_retryable_status(code), "should retry {code}");
    }
    for code in [200, 400, 404, 422] {
        assert!(!is_retryable_status(code), "should not retry {code}");
    }
}
