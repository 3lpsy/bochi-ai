use super::parse::claims;
use crate::catalog::Kind;
use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::is_email;
use serde_json::Value;

/// Who signed in, as the token response tells it. Neither field authenticates anything.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Identity {
    pub email: Option<String>,
    pub plan: Option<SubscriptionPlan>,
}

pub(crate) fn identity(kind: Kind, body: &Value) -> Identity {
    let found = match kind {
        Kind::Codex => codex(body),
        Kind::Claude => claude(body),
        Kind::Antigravity => antigravity(body),
        Kind::Compatible => Identity::default(),
    };
    Identity {
        email: found
            .email
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| is_email(e)),
        plan: found.plan.filter(|p| p.is_offered_by(kind)),
    }
}

// The Codex ID token carries the email and the ChatGPT plan under the OpenAI auth claim.
fn codex(body: &Value) -> Identity {
    let Some(doc) = body
        .get("id_token")
        .or_else(|| body.pointer("/tokens/id_token"))
        .and_then(Value::as_str)
        .and_then(claims)
    else {
        return Identity::default();
    };
    let plan = doc
        .pointer("/https:~1~1api.openai.com~1auth/chatgpt_plan_type")
        .and_then(Value::as_str)
        .and_then(|p| SubscriptionPlan::from_name(&p.to_ascii_lowercase()));
    Identity {
        email: doc["email"].as_str().map(str::to_owned),
        plan,
    }
}

// Claude's token response names the account and its organization; Claude Code's credential file
// keeps `subscriptionType` and `rateLimitTier` instead. The tier alone tells Max 5x from Max 20x,
// so a bare Max stays undetected.
fn claude(body: &Value) -> Identity {
    let email = body
        .pointer("/account/email_address")
        .or_else(|| body.pointer("/account/email"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let text = |paths: &[&str]| {
        paths
            .iter()
            .find_map(|p| body.pointer(p).and_then(Value::as_str))
            .unwrap_or("")
    };
    let tier = text(&[
        "/organization/rate_limit_tier",
        "/claudeAiOauth/rateLimitTier",
    ]);
    let kind = text(&[
        "/organization/organization_type",
        "/claudeAiOauth/subscriptionType",
    ]);
    let plan = if tier.contains("max_20x") {
        Some(SubscriptionPlan::Max20x)
    } else if tier.contains("max_5x") {
        Some(SubscriptionPlan::Max5x)
    } else {
        match kind.trim_start_matches("claude_") {
            "pro" => Some(SubscriptionPlan::Pro),
            "team" => Some(SubscriptionPlan::Team),
            "enterprise" => Some(SubscriptionPlan::Enterprise),
            _ => None,
        }
    };
    Identity { email, plan }
}

// Google's token response names nobody. Sign-in adds the userinfo email and the Cloud Code
// tier beside it, and CLIProxyAPI's credential file keeps `email` the same way.
fn antigravity(body: &Value) -> Identity {
    let plan = match body["tier"].as_str().unwrap_or("") {
        "free-tier" => Some(SubscriptionPlan::Free),
        "g1-pro-tier" => Some(SubscriptionPlan::Pro),
        "g1-ultra-tier" => Some(SubscriptionPlan::Ultra),
        _ => None,
    };
    Identity {
        email: body["email"].as_str().map(str::to_owned),
        plan,
    }
}
