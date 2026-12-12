use bochi_ai_webui_client_usage::usage_filtered;
use bochi_ai_webui_format::{money, number};
use bochi_ai_webui_kit_chart::{Bar, BarChart, Unit};
use bochi_ai_webui_kit_core::{ErrorState, Skeleton, now};
use bochi_ai_webui_kit_form::{Choice, Segmented};
use bochi_ai_wire_usage::{DailyUsageData, UsageListParams};
use chrono::{Days, NaiveDate};
use dioxus::prelude::*;

const DAYS: u64 = 30;

/// What the key's chart counts per day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Spend,
    Requests,
    Tokens,
}

impl Measure {
    const ALL: [Self; 3] = [Self::Spend, Self::Requests, Self::Tokens];
    fn label(self) -> &'static str {
        match self {
            Self::Spend => "Spend",
            Self::Requests => "Requests",
            Self::Tokens => "Tokens",
        }
    }
    fn of(self, row: &DailyUsageData) -> i64 {
        match self {
            Self::Spend => row.spend_micros,
            Self::Requests => row.requests,
            Self::Tokens => row.input_tokens + row.output_tokens,
        }
    }
    fn total(self, value: i64) -> String {
        match self {
            Self::Spend => money(value),
            _ => number(value),
        }
    }
    fn unit(self) -> Unit {
        if self == Self::Spend {
            Unit::Money
        } else {
            Unit::Count
        }
    }
}

/// One bar per day ending `through`, summing every model; days without usage are zero.
pub(crate) fn daily_bars(
    rows: &[DailyUsageData],
    through: NaiveDate,
    measure: Measure,
) -> Vec<Bar> {
    (0..DAYS)
        .rev()
        .filter_map(|back| through.checked_sub_days(Days::new(back)))
        .map(|day| Bar {
            label: day.format("%b %-d").to_string(),
            value: rows
                .iter()
                .filter(|r| r.date == day)
                .map(|r| measure.of(r))
                .sum(),
            secondary: 0,
        })
        .collect()
}

/// The key's spend, requests or tokens per day over the last 30 days (UTC).
#[component]
pub(crate) fn KeySpendChart(key_id: String) -> Element {
    let key = use_signal(|| key_id.clone());
    let mut measure = use_signal(|| Measure::Spend);
    let mut report = use_resource(move || async move {
        let through = now().date_naive();
        let params = UsageListParams {
            start_date: through.checked_sub_days(Days::new(DAYS - 1)),
            end_date: Some(through),
            key: Some(key()),
            ..Default::default()
        };
        usage_filtered(&params).await.map(|r| (through, r.rows))
    });
    let body = match &*report.read() {
        None => rsx! { Skeleton { width: "100%" } },
        Some(Err(e)) => {
            rsx! { ErrorState { message: e.to_string(), onretry: move |_| report.restart() } }
        }
        Some(Ok((through, rows))) => {
            let m = measure();
            let total: i64 = rows.iter().map(|r| m.of(r)).sum();
            let requests: i64 = rows.iter().map(|r| r.requests).sum();
            rsx! {
                p { class: "chart-total",
                    strong { "{m.total(total)}" }
                    if m != Measure::Requests {
                        span { class: "muted", " over {number(requests)} requests" }
                    }
                }
                BarChart { label: format!("{} per day for the last 30 days", m.label()), bars: daily_bars(rows, *through, m), unit: m.unit() }
            }
        }
    };
    let title = format!("Daily {}, last 30 days", measure().label().to_lowercase());
    rsx! {
        section { class: "chart-panel",
            div { class: "section-bar",
                h2 { "{title}" }
                Segmented {
                    label: "Chart metric",
                    value: measure().label().to_string(),
                    options: Measure::ALL.into_iter().map(|m| Choice::new(m.label(), m.label())).collect::<Vec<_>>(),
                    onchange: move |v: String| {
                        if let Some(m) = Measure::ALL.into_iter().find(|m| m.label() == v) {
                            measure.set(m);
                        }
                    },
                }
            }
            {body}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Measure, daily_bars};
    use bochi_ai_wire_usage::DailyUsageData;
    use chrono::NaiveDate;

    fn row(day: u32, model: &str, spend: i64) -> DailyUsageData {
        DailyUsageData {
            date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            team: "t".into(),
            key: "vk-1".into(),
            model: model.into(),
            requests: 1,
            successful: 1,
            input_tokens: 0,
            cached_tokens: 0,
            output_tokens: 0,
            spend_micros: spend,
            plan_requests: 0,
        }
    }

    #[test]
    fn days_sum_across_models_and_gaps_are_zero() {
        let through = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let rows = [row(5, "a", 10), row(5, "b", 5), row(3, "a", 7)];
        let bars = daily_bars(&rows, through, Measure::Spend);
        assert_eq!(bars.len(), 30);
        assert_eq!(bars[29].label, "Dec 5");
        assert_eq!(bars[29].value, 15);
        assert_eq!((bars[28].value, bars[27].value), (0, 7));
        assert_eq!(bars[0].label, "Nov 6");
        assert_eq!(daily_bars(&rows, through, Measure::Requests)[29].value, 2);
    }
}
