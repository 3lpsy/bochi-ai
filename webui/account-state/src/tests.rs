use super::{Credential, Routing, summary};
use bochi_ai_webui_kit_core::Tone;
use bochi_ai_wire_subscriptions::{SubscriptionHealthData, SubscriptionStatusData};
use chrono::DateTime;

fn status(cooldown_until: i64, expiry_warning: bool) -> SubscriptionStatusData {
    SubscriptionStatusData {
        id: "work".into(),
        windows: Vec::new(),
        has_credential: true,
        needs_sign_in: false,
        last_error: None,
        health: Some(SubscriptionHealthData {
            expires_at: None,
            checked_at: None,
            cooldown_until,
            refresh_alert: false,
            expiry_warning,
        }),
    }
}

#[test]
fn one_badge_names_the_most_pressing_state() {
    let now = DateTime::from_timestamp(1_000, 0).unwrap();
    let ready = status(0, false);
    assert_eq!(
        summary(Some(&ready), true, true, now),
        (Tone::Good, "Ready".into())
    );
    assert_eq!(summary(Some(&ready), true, false, now).1, "Paused");
    assert_eq!(
        summary(Some(&status(2_000, true)), true, true, now).1,
        "Cooling down"
    );
    assert_eq!(
        summary(Some(&status(0, true)), true, true, now).1,
        "Expires soon"
    );
    assert_eq!(summary(None, true, true, now).1, "Sign-in required");
    assert_eq!(summary(None, false, true, now).1, "Status unknown");
    assert_eq!(Credential::of(Some(&ready), true), Credential::Connected);
    assert_eq!(Routing::of(Some(&ready), false, false, 0), Routing::Paused);
}
