use bochi_ai_wire_usage::DailyUsageData;
use chrono::{Datelike, NaiveDate};
use std::collections::BTreeMap;

/// One row of a "top N" list: a model or key with its month totals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Leader {
    pub name: String,
    pub requests: i64,
    pub spend_micros: i64,
    /// Requests a subscription plan covered.
    pub plan_requests: i64,
}

/// Month-to-date totals of the daily usage rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MonthTotals {
    pub requests: i64,
    pub successful: i64,
    pub spend_micros: i64,
}

pub(crate) fn month_start(today: NaiveDate) -> NaiveDate {
    today.with_day(1).unwrap_or(today)
}

pub(crate) fn totals(rows: &[DailyUsageData]) -> MonthTotals {
    rows.iter()
        .fold(MonthTotals::default(), |acc, row| MonthTotals {
            requests: acc.requests + row.requests,
            successful: acc.successful + row.successful,
            spend_micros: acc.spend_micros + row.spend_micros,
        })
}

/// The `limit` biggest groups by spend, then by requests, so free local models still rank.
pub(crate) fn leaders(
    rows: &[DailyUsageData],
    group: fn(&DailyUsageData) -> &str,
    limit: usize,
) -> Vec<Leader> {
    let mut sums: BTreeMap<&str, (i64, i64, i64)> = BTreeMap::new();
    for row in rows {
        let entry = sums.entry(group(row)).or_default();
        entry.0 += row.requests;
        entry.1 += row.spend_micros;
        entry.2 += row.plan_requests;
    }
    let mut out = sums
        .into_iter()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, (requests, spend_micros, plan_requests))| Leader {
            name: name.to_owned(),
            requests,
            spend_micros,
            plan_requests,
        })
        .collect::<Vec<_>>();
    out.sort_by(|a, b| {
        (b.spend_micros, b.requests, &a.name).cmp(&(a.spend_micros, a.requests, &b.name))
    });
    out.truncate(limit);
    out
}

/// Failed share of requests as "2.4%", or "—" with no traffic.
pub(crate) fn error_rate(requests: i64, successful: i64) -> String {
    if requests <= 0 {
        return bochi_ai_webui_format::EMPTY.into();
    }
    let failed = (requests - successful).max(0) as f64 * 100.0 / requests as f64;
    format!("{failed:.1}%")
}

#[cfg(test)]
mod tests {
    use super::{error_rate, leaders, month_start, totals};
    use bochi_ai_wire_usage::DailyUsageData;
    use chrono::NaiveDate;

    fn row(model: &str, requests: i64, spend: i64) -> DailyUsageData {
        DailyUsageData {
            date: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
            team: "lab".into(),
            key: "vk-1".into(),
            model: model.into(),
            requests,
            successful: requests - 1,
            input_tokens: 0,
            cached_tokens: 0,
            output_tokens: 0,
            spend_micros: spend,
            plan_requests: 0,
        }
    }

    #[test]
    fn leaders_rank_by_spend_then_requests() {
        let rows = [
            row("local", 90, 0),
            row("opus", 3, 500),
            row("opus", 2, 100),
            row("haiku", 4, 0),
        ];
        let top = leaders(&rows, |r| &r.model, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(
            (top[0].name.as_str(), top[0].requests, top[0].spend_micros),
            ("opus", 5, 600)
        );
        assert_eq!(top[1].name, "local");
        assert_eq!(totals(&rows).requests, 99);
        assert_eq!(totals(&rows).successful, 95);
    }

    #[test]
    fn error_rate_and_month_start() {
        assert_eq!(error_rate(0, 0), "—");
        assert_eq!(error_rate(200, 195), "2.5%");
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(
            month_start(today),
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
    }
}
