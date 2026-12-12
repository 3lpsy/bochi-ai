use bochi_ai_webui_kit_chart::{Bar, BarChart};
use bochi_ai_webui_kit_core::Skeleton;
use bochi_ai_wire_usage::TrafficOverviewData;
use dioxus::prelude::*;

/// Requests per bucket, succeeded over failed, for the selected window.
#[component]
pub(crate) fn Traffic(data: Option<TrafficOverviewData>, span: &'static str) -> Element {
    let Some(data) = data else {
        return rsx! { section { class: "panel traffic", Skeleton { width: "100%" } } };
    };
    let bars = data
        .history
        .iter()
        .map(|b| Bar {
            label: b.start.format("%H:%M").to_string(),
            value: b.successful,
            secondary: b.requests - b.successful,
        })
        .collect::<Vec<_>>();
    let per = match data.bucket_minutes {
        1 => "minute".to_string(),
        60 => "hour".to_string(),
        n => format!("{n} minutes"),
    };
    rsx! {
        section { class: "panel traffic",
            header { class: "panel-head",
                h2 { "Requests per {per}, {span} (UTC)" }
                Link { to: "/requests", "Request logs" }
            }
            BarChart {
                label: "Requests per {per} by outcome",
                bars,
                series: ("Succeeded".to_string(), "Failed".to_string()),
            }
        }
    }
}
