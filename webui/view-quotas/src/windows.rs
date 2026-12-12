use super::account::{Window, countdown};
use bochi_ai_webui_kit_core::now;
use dioxus::prelude::*;

/// Remaining share of each window as a bar, red under 10% and amber under 25%.
#[component]
pub fn WindowBars(windows: Vec<Window>, #[props(default)] compact: bool) -> Element {
    if windows.is_empty() {
        return rsx! { span { class: "muted", "No reading yet" } };
    }
    let at = now();
    rsx! {
        div { class: "window-list",
            for window in windows {
                div { key: "{window.label}", class: if compact { "window-row compact" } else { "window-row" },
                    span { "{window.label}" }
                    div {
                        class: bochi_ai_webui_kit_core::meter_class(100.0 - window.remaining),
                        role: "meter", aria_label: "{window.label} remaining",
                        aria_valuenow: "{window.remaining:.0}", aria_valuemin: "0", aria_valuemax: "100",
                        i { style: "width:{window.remaining:.1}%" }
                    }
                    span { class: "muted",
                        "{window.remaining:.0}% left"
                        if let Some(reset) = window.reset_at { " · resets {countdown(reset, at)}" }
                    }
                }
            }
        }
    }
}
