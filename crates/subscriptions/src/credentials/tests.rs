use super::parse;
use crate::catalog::Kind;
use serde_json::json;
#[test]
fn import_understands_cli_and_desktop_expiry_without_storing_the_file() {
    let claude = json!({"claudeAiOauth":{"accessToken":"local-secret","refreshToken":"next","expiresAt":1900000000000i64},"email":"irrelevant"});
    let parsed = parse(Kind::Claude, &claude).unwrap();
    assert_eq!(parsed.expires_at, Some(1900000000));
    assert!(parse(Kind::Codex, &claude).is_err());
    let codex = json!({"tokens":{"access_token":"local-secret","refresh_token":"next","account_id":"up-1"}});
    assert_eq!(
        parse(Kind::Codex, &codex).unwrap().account_id.as_deref(),
        Some("up-1")
    );
}

#[test]
fn sign_in_reveals_email_and_plan_where_the_provider_states_them() {
    use super::{Identity, identity};
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use bochi_ai_wire_providers::SubscriptionPlan;
    let claims = json!({"email":"Ada@Example.test","https://api.openai.com/auth":{"chatgpt_plan_type":"pro"}});
    let jwt = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(claims.to_string()));
    assert_eq!(
        identity(Kind::Codex, &json!({"access_token":"a","id_token":jwt})),
        Identity {
            email: Some("ada@example.test".into()),
            plan: Some(SubscriptionPlan::Pro)
        }
    );
    let claude = json!({"account":{"email_address":"b@example.test"},
        "organization":{"organization_type":"claude_max","rate_limit_tier":"default_claude_max_20x"}});
    assert_eq!(
        identity(Kind::Claude, &claude).plan,
        Some(SubscriptionPlan::Max20x)
    );
    let bare_max = json!({"organization":{"organization_type":"claude_max"}});
    assert_eq!(identity(Kind::Claude, &bare_max), Identity::default());
    let not_email = json!({"account":{"email_address":"nobody"}});
    assert_eq!(identity(Kind::Claude, &not_email).email, None);
}

#[test]
fn a_claude_code_file_states_its_plan_but_no_email() {
    use super::identity;
    use bochi_ai_wire_providers::SubscriptionPlan;
    let file = |kind: &str, tier: &str| json!({"claudeAiOauth":{"accessToken":"a","subscriptionType":kind,"rateLimitTier":tier}});
    let max = identity(Kind::Claude, &file("max", "default_claude_max_20x"));
    assert_eq!(
        (max.email, max.plan),
        (None, Some(SubscriptionPlan::Max20x))
    );
    assert_eq!(
        identity(Kind::Claude, &file("pro", "default_claude_ai")).plan,
        Some(SubscriptionPlan::Pro)
    );
    assert_eq!(identity(Kind::Claude, &file("max", "")).plan, None);
}

#[test]
fn a_google_sign_in_keeps_its_project_and_reads_the_plan_from_the_tier() {
    use super::{Identity, identity};
    use bochi_ai_wire_providers::SubscriptionPlan;
    let body = json!({"access_token":"google-access","refresh_token":"next","expires_in":3599,
        "email":"Ada@Example.test","project_id":"ada-lab-4821","tier":"g1-ultra-tier"});
    let token = parse(Kind::Antigravity, &body).unwrap();
    assert_eq!(token.account_id.as_deref(), Some("ada-lab-4821"));
    assert!(token.expires_at.is_some());
    assert_eq!(
        identity(Kind::Antigravity, &body),
        Identity {
            email: Some("ada@example.test".into()),
            plan: Some(SubscriptionPlan::Ultra)
        }
    );
    let unknown = json!({"access_token":"a","tier":"standard-tier"});
    assert_eq!(identity(Kind::Antigravity, &unknown), Identity::default());
    // Only an Antigravity credential names its account by project.
    assert_eq!(parse(Kind::Claude, &body).unwrap().account_id, None);
}
