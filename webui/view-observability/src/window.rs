use bochi_ai_webui_kit_form::Choice;
use bochi_ai_webui_paths::{param, with_param};
use chrono::{DateTime, Days, Duration, NaiveDate, Utc};

/// Query keys that narrow the log to one thing, so a link carrying one opens over all retained requests.
const NARROWING: [&str; 5] = ["key", "model", "team", "account", "request"];

/// The request log's time filter: how far back from now the list reaches, or a custom span of days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Window {
    Hour,
    Day,
    Week,
    Month,
    All,
    Custom,
}

impl Window {
    const ALL: [Self; 6] = [
        Self::Hour,
        Self::Day,
        Self::Week,
        Self::Month,
        Self::All,
        Self::Custom,
    ];

    fn value(self) -> &'static str {
        match self {
            Self::Hour => "1h",
            Self::Day => "24h",
            Self::Week => "7d",
            Self::Month => "30d",
            Self::All => "all",
            Self::Custom => "custom",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Hour => "1 hour",
            Self::Day => "24 hours",
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::All => "All retained",
            Self::Custom => "Custom",
        }
    }
    pub(crate) fn parse(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|w| w.value() == value)
            .unwrap_or(Self::Day)
    }
    pub(crate) fn as_str(self) -> &'static str {
        self.value()
    }
    pub(crate) fn choices() -> Vec<Choice> {
        Self::ALL
            .into_iter()
            .map(|w| Choice::new(w.value(), w.label()))
            .collect()
    }
    /// A narrowed route defaults to all retained requests; an unfiltered log defaults to 24 hours.
    pub(crate) fn default_for_route(route: &str) -> Self {
        if NARROWING.iter().any(|k| param(route, k).is_some()) {
            Self::All
        } else {
            Self::Day
        }
    }
    /// Decodes `range` from `route`, falling back to that route's default when absent.
    pub(crate) fn from_route(route: &str) -> Self {
        param(route, "range")
            .and_then(|value| value.parse::<Self>().ok())
            .unwrap_or_else(|| Self::default_for_route(route))
    }
    /// Writes `range` into `route`, omitting it only when `self` matches `route`'s own default.
    pub(crate) fn apply_to_route(self, route: &str) -> String {
        let value = (self != Self::default_for_route(route)).then(|| self.as_str());
        with_param(route, "range", value)
    }
    /// Relative windows move with the clock, so only they can refresh live.
    pub(crate) fn is_relative(self) -> bool {
        !matches!(self, Self::All | Self::Custom)
    }
    /// The lower and upper bounds on request time; `days` is the custom span, both ends included.
    pub(crate) fn bounds(
        self,
        now: DateTime<Utc>,
        days: (NaiveDate, NaiveDate),
    ) -> (Option<DateTime<Utc>>, Option<DateTime<Utc>>) {
        let span = match self {
            Self::Hour => Duration::hours(1),
            Self::Day => Duration::days(1),
            Self::Week => Duration::days(7),
            Self::Month => Duration::days(30),
            Self::All => return (None, None),
            Self::Custom => {
                let start = days.0.and_time(chrono::NaiveTime::MIN).and_utc();
                let end = days.1.checked_add_days(Days::new(1)).unwrap_or(days.1);
                return (
                    Some(start),
                    Some(end.and_time(chrono::NaiveTime::MIN).and_utc()),
                );
            }
        };
        (Some(now - span), None)
    }
    /// What follows the count, such as "42 requests", to name the range in effect.
    pub(crate) fn describe(self, days: (NaiveDate, NaiveDate)) -> String {
        match self {
            Self::Hour => " in the last hour".into(),
            Self::All => ", all retained".into(),
            Self::Custom => format!(
                " from {} to {}",
                days.0.format("%b %-d, %Y"),
                days.1.format("%b %-d, %Y")
            ),
            other => format!(" in the last {}", other.label()),
        }
    }
}

impl std::fmt::Display for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.value())
    }
}

impl std::str::FromStr for Window {
    type Err = ();
    fn from_str(value: &str) -> Result<Self, ()> {
        Self::ALL.into_iter().find(|w| w.value() == value).ok_or(())
    }
}

#[cfg(test)]
mod tests {
    use super::Window;
    use chrono::{NaiveDate, TimeZone, Utc};

    #[test]
    fn a_custom_range_covers_both_whole_days() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 12, 0, 0).unwrap();
        let (since, until) = Window::Custom.bounds(now, (day(1), day(3)));
        assert_eq!(
            since,
            Some(Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap())
        );
        assert_eq!(
            until,
            Some(Utc.with_ymd_and_hms(2026, 12, 4, 0, 0, 0).unwrap())
        );
        assert_eq!(
            Window::Day.bounds(now, (day(1), day(3))),
            (
                Some(Utc.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap()),
                None
            )
        );
        assert_eq!(Window::All.bounds(now, (day(1), day(3))), (None, None));
        assert_eq!(
            Window::Week.describe((day(1), day(3))),
            " in the last 7 days"
        );
        assert_eq!(
            Window::Custom.describe((day(1), day(3))),
            " from Dec 1, 2026 to Dec 3, 2026"
        );
    }

    #[test]
    fn narrowed_routes_preserve_explicit_range_across_filter_changes_and_reloads() {
        assert_eq!(Window::from_route("/requests"), Window::Day);
        assert_eq!(Window::from_route("/requests?key=vk-1"), Window::All);
        assert_eq!(
            Window::from_route("/requests?key=vk-1&range=24h"),
            Window::Day
        );
        assert_eq!(Window::from_route("/requests?range=all"), Window::All);
        // Keeping 24h while narrowing writes range=24h so reload does not flip to All retained.
        assert_eq!(
            Window::Day.apply_to_route("/requests?key=vk-1"),
            "/requests?key=vk-1&range=24h"
        );
        // Keeping All while clearing the last narrowing filter writes range=all for reload.
        assert_eq!(
            Window::All.apply_to_route("/requests"),
            "/requests?range=all"
        );
        // Matching the destination route's default omits redundant range parameters.
        assert_eq!(
            Window::All.apply_to_route("/requests?key=vk-1&range=24h"),
            "/requests?key=vk-1"
        );
        assert_eq!(
            Window::Day.apply_to_route("/requests?range=all"),
            "/requests"
        );
    }
}
