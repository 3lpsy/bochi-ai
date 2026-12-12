use chrono::{DateTime, Utc};

/// Shown wherever a value is absent, instead of "None" or a blank cell.
pub const EMPTY: &str = "—";

pub fn or_empty(value: Option<&str>) -> String {
    value
        .filter(|text| !text.is_empty())
        .unwrap_or(EMPTY)
        .to_owned()
}

/// USD with thousands separators and two decimals; four below one cent so small charges stay visible.
pub fn money(micros: i64) -> String {
    let sign = if micros < 0 { "-" } else { "" };
    let n = micros.unsigned_abs();
    if n != 0 && n < 9_950 {
        return format!("{sign}$0.{:04}", (n + 50) / 100);
    }
    let cents = (n + 5_000) / 10_000;
    let dollars = super::number((cents / 100) as i64);
    format!("{sign}${dollars}.{:02}", cents % 100)
}

/// The tooltip beside a "Plan" charge.
pub const PLAN_NOTE: &str = "Covered by the subscription";

/// A request's or group's cost: "Plan" when a subscription served it for nothing, else `money`.
pub fn charge(micros: i64, served_by_plan: bool) -> String {
    if served_by_plan && micros == 0 {
        "Plan".into()
    } else {
        money(micros)
    }
}

/// "5m ago" or "in 3d"; past a month the date reads better than a count.
pub fn relative_time(then: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let seconds = (now - then).num_seconds();
    let (span, future) = (seconds.unsigned_abs(), seconds < 0);
    let amount = match span {
        0..45 => return "just now".into(),
        45..3_600 => format!("{}m", span.div_ceil(60).max(1)),
        3_600..86_400 => format!("{}h", span / 3_600),
        86_400..2_592_000 => format!("{}d", span / 86_400),
        _ => return then.format("%Y-%m-%d").to_string(),
    };
    if future {
        format!("in {amount}")
    } else {
        format!("{amount} ago")
    }
}

pub fn absolute_time(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M UTC").to_string()
}

/// Turns a wire enum such as `team_admin` into "Team admin".
pub fn label(snake: &str) -> String {
    let mut words = snake.replace('_', " ");
    if let Some(first) = words.get(..1) {
        let upper = first.to_uppercase();
        words.replace_range(..1, &upper);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::{charge, label, money, relative_time};
    use chrono::{TimeZone, Utc};

    #[test]
    fn money_keeps_cents_and_small_charges() {
        for (micros, text) in [
            (0, "$0.00"),
            (50, "$0.0001"),
            (4_200, "$0.0042"),
            (4_249, "$0.0042"),
            (4_250, "$0.0043"),
            (-4_250, "-$0.0043"),
            (9_949, "$0.0099"),
            (9_950, "$0.01"),
            (10_000, "$0.01"),
            (34_860_000, "$34.86"),
            (1_234_567_891, "$1,234.57"),
            (-2_500_000, "-$2.50"),
        ] {
            assert_eq!(money(micros), text);
        }
    }

    #[test]
    fn plan_served_zero_reads_plan_and_any_charge_reads_money() {
        assert_eq!(charge(0, true), "Plan");
        assert_eq!(charge(0, false), "$0.00");
        assert_eq!(charge(1_500_000, true), "$1.50");
    }

    #[test]
    fn relative_time_counts_both_ways_then_falls_back_to_a_date() {
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 12, 0, 0).unwrap();
        let at = |s: i64| now - chrono::Duration::seconds(s);
        assert_eq!(relative_time(at(10), now), "just now");
        assert_eq!(relative_time(at(300), now), "5m ago");
        assert_eq!(relative_time(at(7_200), now), "2h ago");
        assert_eq!(relative_time(at(-3 * 86_400), now), "in 3d");
        assert_eq!(relative_time(at(90 * 86_400), now), "2026-09-06");
        assert_eq!(label("team_admin"), "Team admin");
    }
}
