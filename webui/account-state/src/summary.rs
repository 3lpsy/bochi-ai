use super::{Credential, Routing};
use bochi_ai_webui_kit_core::Tone;
use bochi_ai_wire_subscriptions::SubscriptionStatusData;
use chrono::{DateTime, Utc};

/// The one badge a row has room for: what most needs the operator's attention.
pub fn summary(
    status: Option<&SubscriptionStatusData>,
    read: bool,
    enabled: bool,
    now: DateTime<Utc>,
) -> (Tone, String) {
    let credential = Credential::of(status, read);
    let routing = Routing::of(status, read, enabled, now.timestamp());
    if credential.is_signin_needed() || credential == Credential::Unknown {
        return (credential.tone(), credential.label(now));
    }
    match routing {
        Routing::Ready if credential != Credential::Connected => {
            (credential.tone(), credential.label(now))
        }
        _ => (routing.tone(), routing.label().into()),
    }
}
