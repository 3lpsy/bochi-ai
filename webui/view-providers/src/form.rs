use super::{draft::ProviderDraft, fields::ProviderFields};
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/providers/:id/edit`. Loads the provider so the form starts from it.
#[component]
pub(crate) fn ProviderEdit(id: String) -> Element {
    let lookup = id.clone();
    let mut record = use_resource(move || {
        let id = lookup.clone();
        async move { providers::get(&id).await }
    });
    let read = record.read();
    let name = match &*read {
        Some(Ok(p)) => p.data.name.clone().unwrap_or_else(|| id.clone()),
        _ => id.clone(),
    };
    let crumbs = vec![
        Crumb::link("Providers", Resource::Providers.list()),
        Crumb::link(name.clone(), Resource::Providers.detail(&id)),
        Crumb::here("Edit"),
    ];
    rsx! {
        PageHeader { title: "Edit {name}", crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| record.restart() } },
            Some(Ok(p)) => rsx! {
                ProviderFields { id: Some(id.clone()), version: Some(p.version), draft: ProviderDraft::from_record(&id, &p.data) }
            },
        }
    }
}
