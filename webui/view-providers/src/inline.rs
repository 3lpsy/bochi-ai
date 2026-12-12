use super::{draft::ProviderDraft, fields::ProviderFields, tiles::Tiles};
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton};
use bochi_ai_wire_providers::ProviderCatalogEntryData;
use dioxus::prelude::*;

/// Creates a direct provider inside another form's drawer, then hands back its ID.
#[component]
pub fn ProviderCreate(onsaved: EventHandler<String>, oncancel: EventHandler<()>) -> Element {
    let mut catalog = use_resource(providers::catalog);
    let mut picked = use_signal(|| None::<ProviderCatalogEntryData>);
    if let Some(entry) = picked() {
        return rsx! {
            button { class: "button flip", r#type: "button", onclick: move |_| picked.set(None),
                Icon { name: IconName::ChevronRight } "Choose another type"
            }
            ProviderFields { id: None, version: None, draft: ProviderDraft::from_entry(&entry), onsaved, oncancel }
        };
    }
    rsx! {
        match &*catalog.read() {
            None => rsx! { div { class: "tile-grid", for _ in 0..4 { div { class: "tile", Skeleton { width: "60%" } Skeleton {} } } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| catalog.restart() } },
            Some(Ok(entries)) => rsx! { Tiles { entries: entries.clone(), direct_only: true, onpick: move |entry| picked.set(Some(entry)) } },
        }
    }
}
