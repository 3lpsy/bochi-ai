use bochi_ai_webui_client_records::models;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// Warns, once the pool has a fallback, about its models with no prices: the metered fallback
/// refuses them, so only the pool's accounts serve them.
#[component]
pub(crate) fn UnpricedModels(pool: String) -> Element {
    let listed = use_resource(models::choices);
    let target = format!("pool:{pool}");
    let unpriced = match &*listed.read() {
        Some(Ok(all)) => all
            .iter()
            .filter(|m| {
                m.data.target == target
                    && m.data.request_micros == 0
                    && m.data.input_micros_per_million == 0
                    && m.data.output_micros_per_million == 0
            })
            .map(|m| m.id.clone())
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    if unpriced.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "note warn", role: "status", Icon { name: IconName::Info }
            span {
                "The fallback refuses models with no prices: "
                for (i, id) in unpriced.iter().enumerate() {
                    span { key: "{id}",
                        if i > 0 { ", " }
                        Link { to: Resource::Models.edit(id), "{id}" }
                    }
                }
                ". Set their prices so the fallback can serve them."
            }
        }
    }
}
