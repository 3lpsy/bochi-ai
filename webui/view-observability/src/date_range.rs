use chrono::{Days, NaiveDate};

/// Maximum custom span in days (inclusive), keeping daily chart allocations bounded in WASM.
pub(crate) const MAX_SPAN_DAYS: u64 = 3_650;

/// The custom span from the URL's `from` and `to`, else the last `days` days. Values are untrusted:
/// one that does not parse falls back, end is never before start, and the span is clamped to `MAX_SPAN_DAYS`.
pub(crate) fn custom_days(
    from: &str,
    to: &str,
    today: NaiveDate,
    days: u64,
) -> (NaiveDate, NaiveDate) {
    let first = today
        .checked_sub_days(Days::new(days.saturating_sub(1)))
        .unwrap_or(today);
    let start = from.parse().unwrap_or(first);
    let mut end = to.parse().unwrap_or(today).max(start);
    if let Some(limit) = start.checked_add_days(Days::new(MAX_SPAN_DAYS - 1)) {
        end = end.min(limit);
    }
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::{MAX_SPAN_DAYS, custom_days};
    use chrono::NaiveDate;

    #[test]
    fn bad_or_reversed_dates_fall_back_to_a_sane_span() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert_eq!(custom_days("", "", day(30), 7), (day(24), day(30)));
        assert_eq!(
            custom_days("2026-12-03", "2026-12-01", day(30), 7),
            (day(3), day(3))
        );
        assert_eq!(
            custom_days("junk", "2026-12-28", day(30), 7),
            (day(24), day(28))
        );
    }

    #[test]
    fn extreme_custom_spans_clamp_to_max_span_days() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let (start, end) = custom_days("0001-01-01", "9999-12-31", today, 30);
        let span = (end - start).num_days() + 1;
        assert_eq!(span, MAX_SPAN_DAYS as i64);
    }
}
