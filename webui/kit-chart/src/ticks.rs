use bochi_ai_webui_format::{money, number};

/// How axis labels and tooltips print a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Count,
    /// Microdollars, printed as USD.
    Money,
}

impl Unit {
    pub fn format(self, value: i64) -> String {
        match self {
            Self::Count => compact(value),
            Self::Money => money(value),
        }
    }
    /// The whole value, for tooltips where there is room for every digit.
    pub fn exact(self, value: i64) -> String {
        match self {
            Self::Count => number(value),
            Self::Money => money(value),
        }
    }
}

/// Short counts for axis labels: 1,200 stays whole, larger values become 12k or 3.4M.
fn compact(value: i64) -> String {
    match value.unsigned_abs() {
        0..10_000 => number(value),
        10_000..1_000_000 => format!("{}K", value / 1_000),
        n => {
            let tenths = n / 100_000;
            let sign = if value < 0 { "-" } else { "" };
            match tenths % 10 {
                0 => format!("{sign}{}M", tenths / 10),
                t => format!("{sign}{}.{t}M", tenths / 10),
            }
        }
    }
}

/// Axis ticks from zero past `max` in steps of 1, 2 or 5 times a power of ten, at most five.
pub fn nice_ticks(max: i64) -> Vec<i64> {
    let max = max.max(1);
    let rough = (max as f64 / 4.0).max(1.0);
    let power = 10_f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|candidate| *candidate >= rough)
        .unwrap_or(10.0 * power) as i64;
    let count = (max + step - 1) / step;
    (0..=count).map(|i| i * step).collect()
}

#[cfg(test)]
mod tests {
    use super::{Unit, nice_ticks};

    #[test]
    fn ticks_cover_the_peak_in_round_steps() {
        assert_eq!(nice_ticks(0), vec![0, 1]);
        assert_eq!(nice_ticks(7), vec![0, 2, 4, 6, 8]);
        assert_eq!(nice_ticks(100), vec![0, 50, 100]);
        assert_eq!(nice_ticks(130), vec![0, 50, 100, 150]);
        assert_eq!(
            nice_ticks(4_100_000),
            vec![0, 2_000_000, 4_000_000, 6_000_000]
        );
        for max in [3, 19, 999, 12_345, 987_654_321] {
            let ticks = nice_ticks(max);
            assert!(
                *ticks.last().unwrap() >= max && ticks.len() <= 6,
                "{max}: {ticks:?}"
            );
        }
        assert_eq!(Unit::Count.format(1_250), "1,250");
        assert_eq!(Unit::Count.format(42_000), "42K");
        assert_eq!(Unit::Count.format(3_400_000), "3.4M");
        assert_eq!(Unit::Money.format(2_500_000), "$2.50");
    }
}
