use super::label::window_label;
use super::named::Named;
use bochi_ai_webui_kit_core::Tone;
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_subscriptions::QuotaWindowData;
use chrono::{DateTime, Utc};

/// One quota window, labelled for people.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub label: String,
    pub remaining: f64,
    pub reset_at: Option<DateTime<Utc>>,
}

/// Labels the provider's raw windows for `WindowBars`.
pub fn windows(raw: &[QuotaWindowData]) -> Vec<Window> {
    raw.iter()
        .map(|w| Window {
            label: window_label(&w.label),
            remaining: w.remaining_percent.clamp(0.0, 100.0),
            reset_at: DateTime::from_timestamp(w.reset_at, 0),
        })
        .collect()
}

/// What one account row shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Account {
    pub id: String,
    pub name: String,
    pub windows: Vec<Window>,
    pub state: (Tone, String),
    pub checked_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub can_check_quota: bool,
}
impl TableRow for Account {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl Account {
    pub(crate) fn new(named: &Named, now: DateTime<Utc>) -> Self {
        let status = &named.status;
        let at = |seconds: i64| DateTime::from_timestamp(seconds, 0);
        let health = status.health.as_ref();
        let state = bochi_ai_webui_account_state::summary(Some(status), true, named.enabled, now);
        Self {
            id: status.id.clone(),
            name: named.name.clone(),
            windows: windows(&status.windows),
            state,
            checked_at: health.and_then(|h| h.checked_at).and_then(at),
            error: status.last_error.clone(),
            can_check_quota: named.quota_checkable,
        }
    }
    /// The smallest remaining share, which decides when routing skips the account.
    /// `None` until a check has read at least one window.
    pub(crate) fn tightest(&self) -> Option<f64> {
        self.windows.iter().map(|w| w.remaining).reduce(f64::min)
    }
}

/// "in 2h 14m"; a reset in the past reads "now".
pub(crate) fn countdown(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let minutes = (at - now).num_minutes();
    match minutes {
        ..=0 => "now".into(),
        1..60 => format!("in {minutes}m"),
        60..1_440 => format!("in {}h {}m", minutes / 60, minutes % 60),
        _ => format!("in {}d {}h", minutes / 1_440, minutes % 1_440 / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::countdown;
    use chrono::{Duration, Utc};

    #[test]
    fn countdowns_pick_the_two_largest_units() {
        let now = Utc::now();
        assert_eq!(countdown(now + Duration::minutes(134), now), "in 2h 14m");
        assert_eq!(countdown(now + Duration::minutes(5), now), "in 5m");
        assert_eq!(countdown(now + Duration::hours(50), now), "in 2d 2h");
        assert_eq!(countdown(now - Duration::minutes(1), now), "now");
    }
}
