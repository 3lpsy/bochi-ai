use super::catalog::ModelFacts;
use bochi_ai_webui_format::{PLAN_NOTE, money, number};
use dioxus::prelude::*;

/// The chosen model's limits and price, so the operator knows what a run costs.
#[component]
pub(crate) fn ModelCard(model: ModelFacts) -> Element {
    let price = |micros: i64| {
        if micros == 0 {
            "Free".to_string()
        } else {
            format!("{} / MTok", money(micros))
        }
    };
    rsx! {
        dl { class: "model-card",
            div { dt { "Context" } dd { {number(model.context.into())} } }
            div { dt { "Max output" } dd { {number(model.max_output.into())} } }
            if model.covered {
                div { dt { "Price" } dd { title: "{PLAN_NOTE}", "Subscription" } }
            } else {
                div { dt { "Input" } dd { {price(model.input_micros)} } }
                div { dt { "Output" } dd { {price(model.output_micros)} } }
            }
        }
    }
}
