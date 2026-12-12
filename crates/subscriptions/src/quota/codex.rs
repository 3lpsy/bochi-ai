use super::windows::window;
use crate::{SubscriptionError, catalog::Result, credentials::seconds};
use bochi_ai_wire_subscriptions::QuotaWindowData;
use serde_json::Value;

fn field<'a>(data: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|k| data.get(*k).filter(|v| !v.is_null()))
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
fn family(value: &str) -> Result<String> {
    if value.trim().is_empty()
        || value.len() > 96
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
    {
        return Err(SubscriptionError::Upstream);
    }
    Ok(value.trim().to_ascii_lowercase().replace(' ', "-"))
}
fn group(
    out: &mut Vec<QuotaWindowData>,
    data: &Value,
    model: Option<&str>,
    now: i64,
) -> Result<()> {
    let denied = field(data, &["limit_reached", "limitReached"]) == Some(&Value::Bool(true))
        || data["allowed"] == false;
    let start = out.len();
    for (label, keys) in [
        (
            "primary_window",
            ["primary_window", "primaryWindow", "primary"],
        ),
        (
            "secondary_window",
            ["secondary_window", "secondaryWindow", "secondary"],
        ),
    ] {
        let Some(w) = field(data, &keys) else {
            continue;
        };
        let used = field(w, &["used_percent", "usedPercent"])
            .and_then(number)
            .or_else(|| denied.then_some(100.0))
            .ok_or(SubscriptionError::Upstream)?;
        let reset = field(w, &["reset_at", "resetAt"])
            .and_then(seconds)
            .or_else(|| {
                let raw = field(w, &["reset_after_seconds", "resetAfterSeconds"])?;
                let delta = raw.as_i64().or_else(|| raw.as_str()?.parse().ok())?;
                (delta >= 0).then(|| now.saturating_add(delta))
            })
            .ok_or(SubscriptionError::Upstream)?;
        let name = model.map_or_else(|| label.to_owned(), |m| format!("{m}/{label}"));
        out.push(window(&name, used, reset, model)?);
    }
    if denied {
        let reset = out[start..]
            .iter()
            .filter(|w| w.reset_at > now)
            .map(|w| w.reset_at)
            .min()
            .unwrap_or(now + 300);
        let label = model.map_or_else(|| "provider_limit".to_owned(), |m| format!("{m}/limit"));
        out.push(window(&label, 100., reset, model)?);
    }
    Ok(())
}
pub(super) fn parse(data: &Value, now: i64) -> Result<Vec<QuotaWindowData>> {
    let mut out = Vec::new();
    let general = field(data, &["rate_limit", "rate_limits", "rateLimit"])
        .ok_or(SubscriptionError::Upstream)?;
    group(&mut out, general, None, now)?;
    if let Some(review) = field(
        data,
        &[
            "code_review_rate_limit",
            "code_review_rate_limits",
            "codeReviewRateLimit",
        ],
    ) {
        group(&mut out, review, Some("code-review"), now)?;
    }
    match field(data, &["additional_rate_limits", "additionalRateLimits"]) {
        Some(Value::Object(groups)) if groups.len() <= 128 => {
            for (key, v) in groups {
                group(
                    &mut out,
                    field(v, &["rate_limit", "rateLimit"]).unwrap_or(v),
                    Some(&family(key)?),
                    now,
                )?;
            }
        }
        Some(Value::Array(groups)) if groups.len() <= 128 => {
            for v in groups {
                let name = field(
                    v,
                    &[
                        "limit_name",
                        "limitName",
                        "metered_feature",
                        "meteredFeature",
                    ],
                )
                .and_then(Value::as_str)
                .ok_or(SubscriptionError::Upstream)?;
                group(
                    &mut out,
                    field(v, &["rate_limit", "rateLimit"]).unwrap_or(v),
                    Some(&family(name)?),
                    now,
                )?;
            }
        }
        Some(_) => return Err(SubscriptionError::Upstream),
        None => {}
    }
    Ok(out)
}
