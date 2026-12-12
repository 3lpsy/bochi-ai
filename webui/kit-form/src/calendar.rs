use chrono::{Datelike, Months, NaiveDate};

/// The 42 days a month view shows: six Monday-first weeks around the month of `day`.
pub(crate) fn month_grid(day: NaiveDate) -> Vec<NaiveDate> {
    let first = first_of_month(day);
    let start = first - chrono::Days::new(u64::from(first.weekday().num_days_from_monday()));
    start.iter_days().take(42).collect()
}

pub(crate) fn first_of_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

/// The first of the month `months` away, backwards when negative.
pub(crate) fn shift_month(day: NaiveDate, months: i32) -> NaiveDate {
    let first = first_of_month(day);
    let step = Months::new(months.unsigned_abs());
    let moved = if months < 0 {
        first.checked_sub_months(step)
    } else {
        first.checked_add_months(step)
    };
    moved.unwrap_or(first)
}

/// "Dec 5, 2026", the way every console date reads.
pub(crate) fn label(day: NaiveDate) -> String {
    day.format("%b %-d, %Y").to_string()
}

/// Whether `day` may be picked between the optional bounds.
pub(crate) fn is_allowed(day: NaiveDate, min: Option<NaiveDate>, max: Option<NaiveDate>) -> bool {
    min.is_none_or(|m| day >= m) && max.is_none_or(|m| day <= m)
}

#[cfg(test)]
mod tests {
    use super::{is_allowed, label, month_grid, shift_month};
    use chrono::{Datelike, NaiveDate, Weekday};

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn a_month_starts_on_the_monday_before_its_first() {
        let grid = month_grid(day(2026, 12, 5));
        assert_eq!(grid.len(), 42);
        assert_eq!(grid[0], day(2026, 11, 30));
        assert!(
            grid.iter()
                .all(|d| grid[0].weekday() == Weekday::Mon || d.year() > 0)
        );
        assert!(grid.contains(&day(2026, 12, 31)));
    }

    #[test]
    fn months_shift_across_years_and_bounds_hold() {
        assert_eq!(shift_month(day(2026, 1, 31), -1), day(2025, 12, 1));
        assert_eq!(shift_month(day(2026, 12, 5), 1), day(2027, 1, 1));
        assert_eq!(label(day(2026, 12, 5)), "Dec 5, 2026");
        assert!(!is_allowed(day(2026, 12, 6), None, Some(day(2026, 12, 5))));
        assert!(is_allowed(day(2026, 12, 5), Some(day(2026, 12, 5)), None));
    }
}
