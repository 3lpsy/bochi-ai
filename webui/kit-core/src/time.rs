use chrono::{DateTime, Utc};
use dioxus::prelude::*;

/// The browser's clock; `Utc::now` has no clock on wasm32-unknown-unknown.
pub fn now() -> DateTime<Utc> {
    #[cfg(target_arch = "wasm32")]
    {
        DateTime::from_timestamp_millis(js_sys::Date::now() as i64).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Utc::now()
    }
}

/// A relative time ("5m ago") with the UTC timestamp on hover, or "—" when absent.
#[component]
pub fn Time(at: Option<DateTime<Utc>>, never: Option<String>) -> Element {
    let Some(at) = at else {
        let text = never.unwrap_or_else(|| bochi_ai_webui_format::EMPTY.into());
        return rsx! { span { class: "muted", "{text}" } };
    };
    let absolute = bochi_ai_webui_format::absolute_time(at);
    let relative = bochi_ai_webui_format::relative_time(at, now());
    rsx! {
        time { datetime: "{at.to_rfc3339()}", title: "{absolute}", "{relative}" }
    }
}
