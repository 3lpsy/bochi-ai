use crate::{
    SubscriptionError,
    catalog::{Kind, Result},
    credentials::seconds,
};
use bochi_ai_wire_subscriptions::QuotaWindowData;
use serde_json::Value;

pub(crate) fn windows(kind: Kind, data: &Value, now: i64) -> Result<Vec<QuotaWindowData>> {
    let mut result = Vec::new();
    match kind {
        Kind::Codex => result = super::codex::parse(data, now)?,
        Kind::Claude => {
            for (name, family) in [
                ("five_hour", None),
                ("seven_day", None),
                ("seven_day_oauth_apps", None),
                ("seven_day_opus", Some("opus")),
                ("seven_day_sonnet", Some("sonnet")),
                ("seven_day_haiku", Some("haiku")),
                ("seven_day_cowork", Some("cowork")),
            ] {
                let Some(w) = data.get(name).filter(|v| !v.is_null()) else {
                    continue;
                };
                let used = w["utilization"]
                    .as_f64()
                    .ok_or(SubscriptionError::Upstream)?;
                let reset = seconds(&w["resets_at"]).ok_or(SubscriptionError::Upstream)?;
                result.push(window(name, used, reset, family)?);
            }
        }
        Kind::Antigravity | Kind::Compatible => {
            return Err(SubscriptionError::Invalid("subscription required"));
        }
    }
    if result.is_empty() {
        return Err(SubscriptionError::Upstream);
    }
    Ok(result)
}
pub(super) fn window(
    name: &str,
    used: f64,
    reset: i64,
    family: Option<&str>,
) -> Result<QuotaWindowData> {
    if !used.is_finite() || used < 0.0 {
        return Err(SubscriptionError::Upstream);
    }
    Ok(QuotaWindowData {
        label: name.into(),
        remaining_percent: (100.0 - used).max(0.0),
        reset_at: reset,
        model_family: family.map(str::to_owned),
    })
}
