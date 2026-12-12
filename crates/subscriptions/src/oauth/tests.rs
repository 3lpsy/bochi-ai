use super::{Pkce, authorize_url, exchange::code_fields, pasted_code};
use bochi_ai_wire_providers::ProviderConfigData;
use serde_json::json;

const CODEX: &str = "http://localhost:1455/auth/callback";
const CLAUDE: &str = "http://localhost:54545/callback";

#[test]
fn the_callback_address_of_this_sign_in_yields_its_code() {
    let full = "http://localhost:1455/auth/callback?code=abc&scope=x&state=state-1";
    assert_eq!(pasted_code(full, CODEX, "state-1").unwrap(), "abc");
    let no_scheme = " localhost:54545/callback?code=abc&state=state-1 ";
    assert_eq!(pasted_code(no_scheme, CLAUDE, "state-1").unwrap(), "abc");
    let inline = "http://localhost:54545/callback?code=abc%23state-1";
    assert_eq!(pasted_code(inline, CLAUDE, "state-1").unwrap(), "abc");
}

#[test]
fn a_bare_code_is_still_read() {
    assert_eq!(
        pasted_code(" code-1#state-1 ", CLAUDE, "state-1").unwrap(),
        "code-1"
    );
    assert_eq!(pasted_code("code-2", CODEX, "state-1").unwrap(), "code-2");
    assert!(pasted_code("code-1#other", CLAUDE, "state-1").is_err());
    assert!(pasted_code("two words", CODEX, "state-1").is_err());
}

#[test]
fn an_address_that_is_not_this_sign_in_callback_is_refused() {
    let refused = [
        // Another sign-in's state, and no state at all.
        "http://localhost:1455/auth/callback?code=abc&state=other",
        "http://localhost:1455/auth/callback?code=abc",
        // Another host, port, scheme or path than the redirect.
        "http://example.test:1455/auth/callback?code=abc&state=state-1",
        "http://localhost:54545/auth/callback?code=abc&state=state-1",
        "https://localhost:1455/auth/callback?code=abc&state=state-1",
        "http://localhost:1455/callback?code=abc&state=state-1",
        // The provider's refusal, and an address with no code.
        "http://localhost:1455/auth/callback?error=access_denied&state=state-1",
        "http://localhost:1455/auth/callback?state=state-1",
        "",
    ];
    for pasted in refused {
        assert!(pasted_code(pasted, CODEX, "state-1").is_err(), "{pasted}");
    }
    let long = format!("{CODEX}?state=state-1&code={}", "a".repeat(8192));
    assert!(pasted_code(&long, CODEX, "state-1").is_err());
}

#[test]
fn the_token_exchange_names_the_redirect_the_authorize_address_used() {
    for config in [
        json!({"kind":"claude"}),
        json!({"kind":"codex"}),
        json!({"kind":"codex","redirect_uri":"https://console.example/cb"}),
    ] {
        let provider: ProviderConfigData = serde_json::from_value(config).unwrap();
        let url = url::Url::parse(&authorize_url(&provider, &Pkce::new()).unwrap()).unwrap();
        let authorized = url
            .query_pairs()
            .find(|(k, _)| k == "redirect_uri")
            .unwrap();
        let fields = code_fields(&provider, "code", "verifier", "state").unwrap();
        let exchanged = fields.iter().find(|(k, _)| *k == "redirect_uri").unwrap();
        assert_eq!(authorized.1, exchanged.1);
    }
}

#[test]
fn a_subscription_without_overrides_signs_in_with_the_built_in_client() {
    let provider: ProviderConfigData = serde_json::from_value(json!({"kind":"codex"})).unwrap();
    let url = url::Url::parse(&authorize_url(&provider, &Pkce::new()).unwrap()).unwrap();
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(url.host_str(), Some("auth.openai.com"));
    assert_eq!(query["client_id"], "app_EMoamEEZ73f0CkXaXp7hrann");
    assert_eq!(query["redirect_uri"], "http://localhost:1455/auth/callback");
    assert_eq!(query["codex_cli_simplified_flow"], "true");
    let custom: ProviderConfigData = serde_json::from_value(
        json!({"kind":"claude","oauth_client_id":"own","redirect_uri":"https://console.example/cb"}),
    )
    .unwrap();
    let url = url::Url::parse(&authorize_url(&custom, &Pkce::new()).unwrap()).unwrap();
    assert!(
        url.query_pairs()
            .any(|(k, v)| k == "client_id" && v == "own")
    );
    assert!(url.query_pairs().any(|(k, v)| k == "code" && v == "true"));
}

#[test]
fn a_google_sign_in_asks_for_a_refresh_token_and_keeps_the_secret_out_of_the_link() {
    let provider: ProviderConfigData =
        serde_json::from_value(json!({"kind":"antigravity"})).unwrap();
    let link = authorize_url(&provider, &Pkce::new()).unwrap();
    let url = url::Url::parse(&link).unwrap();
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(url.host_str(), Some("accounts.google.com"));
    assert_eq!(query["access_type"], "offline");
    assert_eq!(
        query["redirect_uri"],
        "http://localhost:51121/oauth-callback"
    );
    assert!(query["scope"].contains("auth/cloud-platform"));
    assert!(!link.contains("GOCSPX"));
    let redirect = "http://localhost:51121/oauth-callback";
    let pasted = format!("{redirect}?state=s1&code=4/0Ab-c1&scope=email");
    assert_eq!(pasted_code(&pasted, redirect, "s1").unwrap(), "4/0Ab-c1");
    assert!(pasted_code(&pasted, redirect, "s2").is_err());
}
