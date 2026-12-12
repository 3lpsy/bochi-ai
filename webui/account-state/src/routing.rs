use bochi_ai_webui_kit_core::Tone;
use bochi_ai_wire_subscriptions::SubscriptionStatusData;

/// Whether the router would pick this account now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    Ready,
    Cooling,
    Exhausted,
    Paused,
    Unavailable,
    Unknown,
}

impl Routing {
    /// `now` is Unix seconds; see `Credential::of` for `status` and `read`.
    pub fn of(
        status: Option<&SubscriptionStatusData>,
        read: bool,
        enabled: bool,
        now: i64,
    ) -> Self {
        if !enabled {
            return Self::Paused;
        }
        if !read {
            return Self::Unknown;
        }
        let Some(status) = status.filter(|s| !s.is_signin_required()) else {
            return Self::Unavailable;
        };
        if status
            .health
            .as_ref()
            .is_some_and(|h| h.cooldown_until > now)
        {
            return Self::Cooling;
        }
        // A spent model-family window limits only that family, not the account.
        let spent = status
            .windows
            .iter()
            .any(|w| w.model_family.is_none() && w.remaining_percent <= 0.0 && w.reset_at > now);
        if spent { Self::Exhausted } else { Self::Ready }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Cooling => "Cooling down",
            Self::Exhausted => "Quota spent",
            Self::Paused => "Paused",
            Self::Unavailable => "Not routing",
            Self::Unknown => "Routing unknown",
        }
    }
    pub const fn tone(self) -> Tone {
        match self {
            Self::Ready => Tone::Good,
            Self::Cooling | Self::Exhausted => Tone::Warn,
            Self::Paused | Self::Unknown => Tone::Neutral,
            Self::Unavailable => Tone::Bad,
        }
    }
}
