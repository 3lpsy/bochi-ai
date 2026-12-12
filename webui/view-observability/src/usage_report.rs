use super::date_range::MAX_SPAN_DAYS;
use bochi_ai_webui_kit_chart::{Bar, Unit};
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_usage::DailyUsageData;
use chrono::NaiveDate;
use std::collections::BTreeMap;

/// What the chart and the share column measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Metric {
    Requests,
    InputTokens,
    OutputTokens,
    Spend,
}

impl Metric {
    pub(crate) const ALL: [Self; 4] = [
        Self::Requests,
        Self::InputTokens,
        Self::OutputTokens,
        Self::Spend,
    ];
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Requests => "Requests",
            Self::InputTokens => "Input tokens",
            Self::OutputTokens => "Output tokens",
            Self::Spend => "Spend",
        }
    }
    /// The stable URL code, so a renamed label never breaks a saved link.
    fn code(self) -> &'static str {
        match self {
            Self::Requests => "requests",
            Self::InputTokens => "input",
            Self::OutputTokens => "output",
            Self::Spend => "spend",
        }
    }
    pub(crate) fn unit(self) -> Unit {
        if self == Self::Spend {
            Unit::Money
        } else {
            Unit::Count
        }
    }
    pub(crate) fn of(self, row: &DailyUsageData) -> i64 {
        match self {
            Self::Requests => row.requests,
            Self::InputTokens => row.input_tokens,
            Self::OutputTokens => row.output_tokens,
            Self::Spend => row.spend_micros,
        }
    }
}

/// How the breakdown table groups rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Team,
    Key,
    Model,
}

impl Group {
    pub(crate) const ALL: [Self; 3] = [Self::Team, Self::Key, Self::Model];
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Team => "Team",
            Self::Key => "Virtual key",
            Self::Model => "Model",
        }
    }
    fn code(self) -> &'static str {
        match self {
            Self::Team => "team",
            Self::Key => "key",
            Self::Model => "model",
        }
    }
    fn of(self, row: &DailyUsageData) -> &str {
        match self {
            Self::Team => &row.team,
            Self::Key => &row.key,
            Self::Model => &row.model,
        }
    }
}

/// Metric and group travel in the URL by code.
macro_rules! url_code {
    ($t:ty) => {
        impl std::fmt::Display for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.code())
            }
        }
        impl std::str::FromStr for $t {
            type Err = ();
            fn from_str(value: &str) -> Result<Self, ()> {
                Self::ALL.into_iter().find(|v| v.code() == value).ok_or(())
            }
        }
    };
}
url_code!(Metric);
url_code!(Group);

/// One breakdown row; `share` is this group's part of the selected metric, 0 to 100.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GroupRow {
    pub id: String,
    pub name: String,
    pub requests: i64,
    pub input: i64,
    pub output: i64,
    pub spend: i64,
    /// Requests a plan covered; with no spend the Spend cell reads "Plan".
    pub plan: i64,
    pub share: f64,
}

impl TableRow for GroupRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

/// One bar per day from `start` to `end`, zero on days without rows, so the axis stays even.
pub(crate) fn daily(
    rows: &[DailyUsageData],
    metric: Metric,
    start: NaiveDate,
    end: NaiveDate,
) -> Vec<Bar> {
    let mut sums = BTreeMap::<NaiveDate, i64>::new();
    for row in rows {
        *sums.entry(row.date).or_default() += metric.of(row);
    }
    start
        .iter_days()
        .take_while(|day| *day <= end)
        .take(MAX_SPAN_DAYS as usize)
        .map(|day| Bar {
            label: day.format("%b %-d").to_string(),
            value: sums.get(&day).copied().unwrap_or(0),
            secondary: 0,
        })
        .collect()
}

/// Totals per group, largest first by the metric; `name` resolves a group's ID for display.
pub(crate) fn breakdown(
    rows: &[DailyUsageData],
    group: Group,
    metric: Metric,
    name: impl Fn(&str) -> String,
) -> Vec<GroupRow> {
    let mut groups = BTreeMap::<String, GroupRow>::new();
    let mut whole = 0_i64;
    for row in rows {
        let id = group.of(row);
        let out = groups.entry(id.to_owned()).or_insert_with(|| GroupRow {
            id: id.to_owned(),
            name: name(id),
            ..Default::default()
        });
        out.requests += row.requests;
        out.input += row.input_tokens;
        out.output += row.output_tokens;
        out.spend += row.spend_micros;
        out.plan += row.plan_requests;
        whole += metric.of(row);
    }
    let mut list = groups.into_values().collect::<Vec<_>>();
    for row in &mut list {
        let part = match metric {
            Metric::Requests => row.requests,
            Metric::InputTokens => row.input,
            Metric::OutputTokens => row.output,
            Metric::Spend => row.spend,
        };
        row.share = if whole > 0 {
            part as f64 * 100.0 / whole as f64
        } else {
            0.0
        };
    }
    list.sort_by(|a, b| b.share.total_cmp(&a.share).then(a.name.cmp(&b.name)));
    list
}

#[cfg(test)]
mod tests {
    use super::{Group, Metric, breakdown, daily};
    use bochi_ai_wire_usage::DailyUsageData;
    use chrono::NaiveDate;

    fn row(day: u32, team: &str, requests: i64) -> DailyUsageData {
        DailyUsageData {
            date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            team: team.into(),
            key: "vk-1".into(),
            model: "qwen3.8-27b".into(),
            requests,
            successful: requests,
            input_tokens: 10,
            cached_tokens: 0,
            output_tokens: 5,
            spend_micros: 0,
            plan_requests: 0,
        }
    }

    #[test]
    fn days_without_rows_are_zero_and_groups_share_the_metric() {
        let rows = [row(1, "lab", 3), row(3, "lab", 1), row(3, "east", 4)];
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let bars = daily(&rows, Metric::Requests, start, end);
        assert_eq!(
            bars.iter().map(|b| b.value).collect::<Vec<_>>(),
            [3, 0, 5, 0]
        );
        assert_eq!(bars[0].label, "Dec 1");
        let groups = breakdown(&rows, Group::Team, Metric::Requests, |id| id.to_uppercase());
        assert_eq!(groups[0].name, "EAST");
        assert_eq!((groups[1].requests, groups[1].share), (4, 50.0));
    }

    #[test]
    fn metric_and_group_round_trip_by_code() {
        for metric in Metric::ALL {
            assert_eq!(metric.to_string().parse::<Metric>(), Ok(metric));
        }
        assert_eq!("input".parse::<Metric>(), Ok(Metric::InputTokens));
        assert!("Input tokens".parse::<Metric>().is_err());
        assert_eq!("key".parse::<Group>(), Ok(Group::Key));
    }

    #[test]
    fn daily_caps_bar_count_at_max_span_days() {
        let (start, end) = (
            NaiveDate::from_ymd_opt(1, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(9999, 12, 31).unwrap(),
        );
        let bars = daily(&[], Metric::Requests, start, end);
        assert_eq!(bars.len(), super::MAX_SPAN_DAYS as usize);
    }
}
