use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_kit_core::now;
use dioxus::prelude::*;

/// "4:05" for a countdown in seconds; never negative.
pub(crate) fn clock(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The current time in seconds, ticking once a second while the component is mounted.
pub(crate) fn use_clock() -> Signal<i64> {
    let mut at = use_signal(|| now().timestamp());
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(1_000).await;
            at.set(now().timestamp());
        }
    });
    at
}

/// The paste field's own message out of a failed callback, else the whole error.
pub(crate) fn paste_error(error: &ApiError) -> String {
    match error {
        ApiError::Fields(found) => field(found),
        other => other.to_string(),
    }
}

fn field(found: &FieldErrors) -> String {
    found
        .get("response")
        .map_or_else(|| found.to_string(), str::to_owned)
}
