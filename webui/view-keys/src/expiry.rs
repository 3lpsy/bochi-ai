use chrono::{DateTime, Duration, NaiveDate, Utc};

/// The expiry choices on the key form. Custom takes a date and expires at 00:00 UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Expiry {
    Never,
    Days(i64),
    Custom,
}

impl Expiry {
    pub(crate) const PRESETS: [(Expiry, &'static str, &'static str); 5] = [
        (Self::Never, "never", "Never"),
        (Self::Days(30), "30d", "30 days"),
        (Self::Days(90), "90d", "90 days"),
        (Self::Days(365), "1y", "1 year"),
        (Self::Custom, "custom", "Custom date"),
    ];

    pub(crate) fn code(self) -> &'static str {
        Self::PRESETS
            .iter()
            .find(|(expiry, ..)| *expiry == self)
            .map_or("never", |(_, code, _)| code)
    }
    pub(crate) fn from_code(code: &str) -> Self {
        Self::PRESETS
            .iter()
            .find(|(_, c, _)| *c == code)
            .map_or(Self::Never, |(expiry, ..)| *expiry)
    }

    /// The instant to store, or an error message for the date field.
    pub(crate) fn resolve(
        self,
        date: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, &'static str> {
        match self {
            Self::Never => Ok(None),
            Self::Days(days) => Ok(Some(now + Duration::days(days))),
            Self::Custom => {
                let day = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d")
                    .map_err(|_| "Pick the day the key stops working.")?;
                let at = day.and_hms_opt(0, 0, 0).map(|t| t.and_utc());
                at.filter(|at| *at > now)
                    .map(Some)
                    .ok_or("Pick a day after today.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Expiry;
    use chrono::{TimeZone, Utc};

    #[test]
    fn presets_and_custom_dates_resolve_to_future_instants() {
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 9, 30, 0).unwrap();
        assert_eq!(Expiry::Never.resolve("", now), Ok(None));
        assert_eq!(
            Expiry::Days(30).resolve("", now),
            Ok(Some(Utc.with_ymd_and_hms(2027, 1, 4, 9, 30, 0).unwrap()))
        );
        assert_eq!(
            Expiry::Custom.resolve("2027-01-01", now),
            Ok(Some(Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap()))
        );
        assert!(Expiry::Custom.resolve("2026-12-05", now).is_err());
        assert!(Expiry::Custom.resolve("soon", now).is_err());
        assert_eq!(Expiry::from_code(Expiry::Days(90).code()), Expiry::Days(90));
    }
}
