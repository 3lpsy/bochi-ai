use bochi_ai_webui_kit_core::Tone;
use bochi_ai_wire_keys::KeyStatus;

/// How the console shows the server's key status.
pub trait StatusView {
    fn label(self) -> &'static str;
    fn tone(self) -> Tone;
    /// A revoked key is final: it cannot be edited, rotated or re-enabled.
    fn is_final(&self) -> bool;
}

impl StatusView for KeyStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Disabled => "Disabled",
            Self::Expired => "Expired",
            Self::Revoked => "Revoked",
        }
    }
    fn tone(self) -> Tone {
        match self {
            Self::Active => Tone::Good,
            Self::Disabled => Tone::Warn,
            Self::Expired => Tone::Neutral,
            Self::Revoked => Tone::Bad,
        }
    }
    fn is_final(&self) -> bool {
        *self == Self::Revoked
    }
}

/// The status a filter value names, using the wire spelling.
pub(crate) fn parse(value: &str) -> Option<KeyStatus> {
    KeyStatus::ALL.into_iter().find(|s| code(*s) == value)
}
pub(crate) fn code(status: KeyStatus) -> &'static str {
    match status {
        KeyStatus::Active => "active",
        KeyStatus::Disabled => "disabled",
        KeyStatus::Expired => "expired",
        KeyStatus::Revoked => "revoked",
    }
}

#[cfg(test)]
mod tests {
    use bochi_ai_wire_keys::KeyStatus;

    #[test]
    fn filter_codes_round_trip_the_wire_spelling() {
        for status in KeyStatus::ALL {
            let wire = serde_json::to_value(status).unwrap();
            assert_eq!(wire, super::code(status));
            assert_eq!(super::parse(super::code(status)), Some(status));
        }
        assert_eq!(super::parse("blocked"), None);
    }
}
