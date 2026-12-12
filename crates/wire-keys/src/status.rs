use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A key's lifecycle state, derived on read from the stored `revoked`, `blocked` and `expires`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyStatus {
    Active,
    Disabled,
    Expired,
    Revoked,
}

impl KeyStatus {
    pub const ALL: [Self; 4] = [Self::Active, Self::Disabled, Self::Expired, Self::Revoked];

    /// Revocation is final, so it wins; an expired key stays expired even while disabled.
    pub fn derive(
        revoked: bool,
        blocked: bool,
        expires: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        if revoked {
            Self::Revoked
        } else if expires.is_some_and(|at| at <= now) {
            Self::Expired
        } else if blocked {
            Self::Disabled
        } else {
            Self::Active
        }
    }
    pub fn of(key: &crate::VirtualKeyData, now: DateTime<Utc>) -> Self {
        Self::derive(key.revoked, key.blocked, key.expires, now)
    }
    pub fn is_usable(self) -> bool {
        self == Self::Active
    }
}

#[cfg(test)]
mod tests {
    use super::KeyStatus;
    use chrono::{Duration, Utc};

    #[test]
    fn revocation_then_expiry_then_disable_decide_the_status() {
        let now = Utc::now();
        let past = Some(now - Duration::seconds(1));
        let future = Some(now + Duration::days(1));
        for (revoked, blocked, expires, expected) in [
            (true, true, past, KeyStatus::Revoked),
            (false, true, past, KeyStatus::Expired),
            (false, true, future, KeyStatus::Disabled),
            (false, false, future, KeyStatus::Active),
            (false, false, None, KeyStatus::Active),
        ] {
            assert_eq!(KeyStatus::derive(revoked, blocked, expires, now), expected);
        }
        assert_eq!(
            serde_json::to_value(KeyStatus::Disabled).unwrap(),
            "disabled"
        );
    }
}
