use crate::{SubscriptionError::Invalid, catalog::Result};
use serde_json::Value;

const INELIGIBLE: &str = "Google does not offer Antigravity to this account.";

/// What Cloud Code's `loadCodeAssist` says about a signed-in account.
#[derive(Debug, PartialEq)]
pub(super) struct Standing {
    /// The Cloud project requests are billed to; absent until the account is onboarded.
    pub project: Option<String>,
    pub tier: Option<String>,
}

fn field<'a>(data: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|k| data.get(*k).filter(|v| !v.is_null()))
}

fn is_tier(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A real Cloud project ID, not one of the placeholders Cloud Code hands out.
pub(super) fn is_project(id: &str) -> bool {
    let bytes = id.as_bytes();
    (6..=30).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && !id.ends_with('-')
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
        && !matches!(
            id,
            "default-cli-project" | "outside-of-project" | "agy-sobi-project"
        )
}

/// The project in a `loadCodeAssist` or finished `onboardUser` reply: a string or `{id}`.
pub(super) fn project(data: &Value) -> Option<String> {
    let value = field(
        data,
        &["cloudaicompanionProject", "cloudaicompanion_project"],
    )?;
    value
        .as_str()
        .or_else(|| value["id"].as_str())
        .map(|id| id.trim().trim_start_matches("projects/"))
        .filter(|id| is_project(id))
        .map(str::to_owned)
}

fn tier_id(data: &Value, keys: &[&str]) -> Option<String> {
    field(data, keys)?["id"]
        .as_str()
        .filter(|id| is_tier(id))
        .map(str::to_owned)
}

/// Reads the project and tier, refusing an account Google marks ineligible for its tier.
pub(super) fn standing(loaded: &Value) -> Result<Standing> {
    let default = || {
        field(loaded, &["allowedTiers", "allowed_tiers"])?
            .as_array()?
            .iter()
            .find(|t| t["isDefault"] == true || t["is_default"] == true)?["id"]
            .as_str()
            .filter(|id| is_tier(id))
            .map(str::to_owned)
    };
    let tier = tier_id(loaded, &["paidTier", "paid_tier"])
        .or_else(|| tier_id(loaded, &["currentTier", "current_tier"]))
        .or_else(default);
    if let Some(denied) = field(loaded, &["ineligibleTiers", "ineligible_tiers"]) {
        let denied = denied.as_array().ok_or(Invalid(INELIGIBLE))?;
        let refused = |entry: &Value| {
            let id = field(entry, &["tierId", "tier_id"]).and_then(Value::as_str);
            match (&tier, id) {
                (Some(own), Some(id)) => own.eq_ignore_ascii_case(id),
                _ => true,
            }
        };
        if denied.iter().any(refused) {
            return Err(Invalid(INELIGIBLE));
        }
    }
    Ok(Standing {
        project: project(loaded),
        tier,
    })
}

/// The path of an `onboardUser` operation to poll, or nothing for a name that is not one.
pub(super) fn operation_path(reply: &Value) -> Option<String> {
    let name = reply["name"].as_str()?;
    let plain = (1..=256).contains(&name.len())
        && !name.starts_with('/')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b));
    plain.then(|| format!("/v1internal/{name}"))
}
