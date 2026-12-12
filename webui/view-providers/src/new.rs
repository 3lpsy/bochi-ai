use super::{draft::ProviderDraft, fields::ProviderFields, tiles::Tiles};
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{
    Crumb, EmptyState, ErrorState, Icon, IconName, PageHeader, Skeleton,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_providers::ProviderAuthStyle;
use dioxus::prelude::*;

/// `/providers/new`: pick a catalog tile, then fill the form it prefills.
#[component]
pub fn ProviderNew(preset: Option<String>) -> Element {
    let mut catalog = use_resource(providers::catalog);
    let crumbs = vec![
        Crumb::link("Providers", Resource::Providers.list()),
        Crumb::here("New"),
    ];
    if let Some(id) = preset.as_deref()
        && let Some(Ok(entries)) = &*catalog.read()
    {
        let Some(entry) = entries
            .iter()
            .find(|entry| entry.id == id && entry.auth_style != ProviderAuthStyle::Subscription)
        else {
            return rsx! { EmptyState { title: "Provider type not found", body: "Choose a provider from the catalog.",
            action: rsx! { Link { class: "button", to: Resource::Providers.create(), "Choose a provider" } } } };
        };
        let draft = ProviderDraft::from_entry(entry);
        return rsx! {
            PageHeader {
                title: "Create {entry.name} provider",
                crumbs,
                subtitle: entry.description.clone(),
                actions: rsx! {
                    Link { class: "button flip", to: Resource::Providers.create(),
                        Icon { name: IconName::ChevronRight } "Choose another type"
                    }
                },
            }
            ProviderFields { id: None, version: None, draft }
        };
    }
    rsx! {
        PageHeader { title: "Create provider", crumbs, subtitle: "Start from the kind of upstream. The form fills in what Bochi already knows." }
        match &*catalog.read() {
            None => rsx! { div { class: "tile-grid", for _ in 0..6 { div { class: "tile", Skeleton { width: "60%" } Skeleton {} } } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| catalog.restart() } },
            Some(Ok(entries)) => rsx! { Tiles { entries: entries.clone() } },
        }
    }
}
