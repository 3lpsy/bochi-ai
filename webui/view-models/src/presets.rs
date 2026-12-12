use super::units::{per_million, tokens};
use bochi_ai_webui_client_records::presets;
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton};
use bochi_ai_webui_kit_form::{Choice, Segmented};
use bochi_ai_webui_kit_table::{SearchInput, use_query_state};
use bochi_ai_webui_paths::{Resource, param, with_param};
use bochi_ai_wire_models::{ModelCapability, ModelPresetData};
use dioxus::prelude::*;

/// Keep a provider or pool preselection when moving between the catalog and a preset form.
pub(crate) fn preset_route(id: Option<&str>) -> String {
    let source = history().current_route();
    let mut path = id.map_or_else(
        || Resource::Models.create(),
        |id| Resource::Models.create_from(id),
    );
    for name in ["target", "max_input", "max_output"] {
        path = with_param(&path, name, param(&source, name).as_deref());
    }
    path
}

/// "Start from a model": known models fill limits and prices; Blank starts empty.
#[component]
pub(crate) fn PresetPicker() -> Element {
    let mut list = use_resource(presets::list);
    let mut query = use_query_state("q", String::new());
    let mut vendor = use_query_state("vendor", String::new());
    let read = list.read();
    let all = match &*read {
        None => {
            return rsx! { div { class: "tile-grid", for _ in 0..6 { div { class: "tile", Skeleton { width: "60%" } Skeleton {} } } } };
        }
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| list.restart() } };
        }
        Some(Ok(all)) => all.clone(),
    };
    let mut vendors = all.iter().map(|p| p.vendor.clone()).collect::<Vec<_>>();
    vendors.sort();
    vendors.dedup();
    let needle = query().trim().to_lowercase();
    let shown = all
        .into_iter()
        .filter(|p| vendor.read().is_empty() || p.vendor == *vendor.read())
        .filter(|p| {
            needle.is_empty()
                || [&p.name, &p.vendor, &p.upstream_model]
                    .iter()
                    .any(|t| t.to_lowercase().contains(&needle))
        })
        .collect::<Vec<_>>();
    let vendor_choices = std::iter::once(Choice::new("", "All"))
        .chain(vendors.iter().map(|v| Choice::new(v.clone(), v.clone())))
        .collect::<Vec<_>>();
    let narrowed = !needle.is_empty() || !vendor.read().is_empty();
    rsx! {
        div { class: "filter-bar",
            div { class: "filters",
                SearchInput { label: "Search models", value: query(), oninput: move |text| query.set(text) }
                if vendors.len() > 1 {
                    Segmented { label: "Vendor", value: vendor(), options: vendor_choices, onchange: move |v| vendor.set(v) }
                }
            }
        }
        if shown.is_empty() && narrowed {
            p { class: "muted preset-empty", role: "status",
                "No presets match. Clear the search, or start from a blank model."
            }
        }
        ul { class: "tile-grid",
            li {
                Link { class: "tile", to: preset_route(Some("blank")),
                    div { class: "tile-head", span { class: "tile-title", "Blank model" } Icon { name: IconName::Plus } }
                    p { class: "tile-body", "Any upstream model. You enter its limits and prices." }
                }
            }
            for preset in shown {
                li { key: "{preset.id}", PresetTile { preset: preset.clone() } }
            }
        }
    }
}

#[component]
fn PresetTile(preset: ModelPresetData) -> Element {
    let price = if preset.input_micros_per_million == 0 && preset.output_micros_per_million == 0 {
        "Free".to_string()
    } else {
        format!(
            "{} in · {} out per 1M",
            per_million(preset.input_micros_per_million),
            per_million(preset.output_micros_per_million)
        )
    };
    rsx! {
        Link { class: "tile", to: preset_route(Some(&preset.id)),
            div { class: "tile-head",
                span { class: "tile-title", "{preset.name}" }
                span { class: "chip", "{preset.vendor}" }
            }
            div { class: "tile-meta",
                code { "{preset.upstream_model}" }
            }
            div { class: "tile-meta",
                span { "{tokens(preset.max_input_tokens)} context" }
                span { "{tokens(preset.max_output_tokens)} output" }
                span { "{price}" }
            }
            if !preset.capabilities.is_empty() {
                span { class: "tile-meta muted",
                    {preset.capabilities.iter().map(|c| capability_label(*c)).collect::<Vec<_>>().join(" · ")}
                }
            }
            span { class: "tile-source muted", "{preset.source}" }
        }
    }
}

pub(crate) const CAPABILITIES: [ModelCapability; 4] = [
    ModelCapability::Vision,
    ModelCapability::Tools,
    ModelCapability::Reasoning,
    ModelCapability::Embeddings,
];

pub(crate) const fn capability_label(capability: ModelCapability) -> &'static str {
    match capability {
        ModelCapability::Vision => "Vision",
        ModelCapability::Tools => "Tools",
        ModelCapability::Reasoning => "Reasoning",
        ModelCapability::Embeddings => "Embeddings",
    }
}
