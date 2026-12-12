use super::standing::{operation_path, project, standing};
use crate::{
    SubscriptionError::{self, Invalid},
    catalog::{Kind, Result},
    remote,
};
use bochi_ai_antigravity::USER_AGENT;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_providers::is_provider_token;
use bochi_ai_wire_subscriptions::is_email;
use reqwest::Client;
use serde_json::{Value, json};
use std::time::Duration;

pub(super) const BASE: &str = "https://daily-cloudcode-pa.googleapis.com";
const USERINFO: &str = "https://www.googleapis.com/oauth2/v2/userinfo?alt=json";
const REFUSED: &str = "Google refused this account for Antigravity. Its access may be suspended.";
const POLLS: usize = 15;

fn post(upstream: &Client, access: &str, method: &str, body: Value) -> reqwest::RequestBuilder {
    upstream
        .post(format!("{BASE}/v1internal:{method}"))
        .bearer_auth(access)
        .header("user-agent", USER_AGENT)
        .json(&body)
}

// A refusal here is Google judging the account, not the sign-in code.
fn refused(e: SubscriptionError) -> SubscriptionError {
    match e {
        SubscriptionError::Unauthorized => Invalid(REFUSED),
        other => other,
    }
}

/// Completes Google's token response with what it leaves out: the verified email, the Cloud
/// Code tier and the Cloud project every Antigravity request names. Other kinds pass through.
pub(crate) async fn describe(kind: Kind, body: Value, upstream: &Client) -> Result<Value> {
    if kind != Kind::Antigravity {
        return Ok(body);
    }
    Unit::new(Operation::ProviderOnboard)
        .with_destination(kind.name())
        .run_result(complete(body, upstream))
        .await
}

async fn complete(mut body: Value, upstream: &Client) -> Result<Value> {
    let access = body["access_token"]
        .as_str()
        .filter(|t| is_provider_token(t))
        .ok_or(SubscriptionError::Upstream)?
        .to_owned();
    let who = remote::json(
        upstream
            .get(USERINFO)
            .bearer_auth(&access)
            .header("user-agent", USER_AGENT),
    )
    .await
    .map_err(refused)?;
    let email = who["email"]
        .as_str()
        .filter(|_| who["verified_email"] == true)
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| is_email(e));
    let load = json!({"metadata":{"ideType":"ANTIGRAVITY"},"mode":"FULL_ELIGIBILITY_CHECK"});
    let loaded = remote::json(post(upstream, &access, "loadCodeAssist", load))
        .await
        .map_err(refused)?;
    let account = standing(&loaded)?;
    let project = match account.project {
        Some(project) => project,
        None => onboard(upstream, &access, account.tier.as_deref()).await?,
    };
    body["email"] = json!(email);
    body["project_id"] = json!(project);
    body["tier"] = json!(account.tier);
    Ok(body)
}

// An account new to Antigravity has no project until `onboardUser` finishes creating one.
async fn onboard(upstream: &Client, access: &str, tier: Option<&str>) -> Result<String> {
    let body = json!({"tierId":tier.unwrap_or("free-tier"),"metadata":{"ideType":"ANTIGRAVITY"}});
    let mut reply = remote::json(post(upstream, access, "onboardUser", body))
        .await
        .map_err(refused)?;
    for _ in 0..POLLS {
        if reply["done"] == true {
            return project(&reply["response"]).ok_or(SubscriptionError::Upstream);
        }
        let path = operation_path(&reply).ok_or(SubscriptionError::Upstream)?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let poll = upstream
            .get(format!("{BASE}{path}"))
            .bearer_auth(access)
            .header("user-agent", USER_AGENT);
        reply = remote::json(poll).await.map_err(refused)?;
    }
    Err(Invalid(
        "Google is still setting up this account for Antigravity. Sign in again in a minute.",
    ))
}
