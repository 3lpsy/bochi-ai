use bochi_ai_webui_kit_core::Tone;
use bochi_ai_wire_subscriptions::SubscriptionStatusData;
use chrono::{DateTime, Utc};

/// Whether the account's credential works, as the badge says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Credential {
    Connected,
    Expiring(Option<DateTime<Utc>>),
    RefreshFailed,
    SignInRequired,
    /// The status read failed; nothing is known either way.
    Unknown,
}

impl Credential {
    /// `status` is `None` for an account the monitor has no record of; `read` is false when the
    /// status request itself failed.
    pub fn of(status: Option<&SubscriptionStatusData>, read: bool) -> Self {
        if !read {
            return Self::Unknown;
        }
        let Some(status) = status else {
            return Self::SignInRequired;
        };
        let health = status.health.as_ref();
        if status.is_signin_required() {
            Self::SignInRequired
        } else if health.is_some_and(|h| h.refresh_alert) {
            Self::RefreshFailed
        } else if let Some(h) = health.filter(|h| h.expiry_warning) {
            Self::Expiring(h.expires_at.and_then(|at| DateTime::from_timestamp(at, 0)))
        } else {
            Self::Connected
        }
    }
    pub fn label(self, now: DateTime<Utc>) -> String {
        match self {
            Self::Connected => "Connected".into(),
            Self::Expiring(Some(at)) => {
                format!("Expires {}", bochi_ai_webui_format::relative_time(at, now))
            }
            Self::Expiring(None) => "Expires soon".into(),
            Self::RefreshFailed => "Refresh failed".into(),
            Self::SignInRequired => "Sign-in required".into(),
            Self::Unknown => "Status unknown".into(),
        }
    }
    pub const fn tone(self) -> Tone {
        match self {
            Self::Connected => Tone::Good,
            Self::Expiring(_) => Tone::Warn,
            Self::RefreshFailed | Self::SignInRequired => Tone::Bad,
            Self::Unknown => Tone::Neutral,
        }
    }
    pub const fn is_signin_needed(self) -> bool {
        matches!(self, Self::SignInRequired | Self::RefreshFailed)
    }
}
