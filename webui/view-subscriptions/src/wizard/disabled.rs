use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Icon, IconName, use_toaster};
use bochi_ai_wire_meta::RecordUpdateData;
use bochi_ai_wire_providers::{ProviderData, ProviderKind};
use dioxus::prelude::*;

/// The kind's provider when every provider of that kind is switched off. Sign-in refuses then,
/// rather than creating a second provider beside the disabled one.
pub(super) fn disabled_provider(all: &[ProviderData], kind: ProviderKind) -> Option<String> {
    let of_kind = all.iter().filter(|p| p.data.kind == kind);
    if of_kind.clone().any(|p| p.data.enabled) {
        return None;
    }
    of_kind
        .min_by_key(|p| p.id != kind.name())
        .map(|p| p.id.clone())
}

async fn enable(id: &str) -> Result<(), ApiError> {
    let mut record = providers::get(id).await?;
    record.data.enabled = true;
    let update = RecordUpdateData {
        version: record.version,
        data: record.data,
    };
    providers::update(id, &update).await.map(|_| ())
}

/// Says the provider is off and offers to switch it on, instead of a sign-in that would fail.
#[component]
pub(super) fn DisabledNotice(
    provider: String,
    name: String,
    onenabled: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let id = provider;
    rsx! {
        div { class: "note warn", role: "alert",
            Icon { name: IconName::Alert }
            span { "The {name} provider is disabled. Enable it to connect accounts." }
            button { r#type: "button", class: "button", disabled: busy(),
                onclick: move |_| {
                    let id = id.clone();
                    spawn(async move {
                        busy.set(true);
                        let result = enable(&id).await;
                        busy.set(false);
                        match result {
                            Ok(()) => { toaster.success("Provider enabled"); onenabled.call(()); }
                            Err(error) => toaster.error(error.to_string()),
                        }
                    });
                },
                "Enable provider"
            }
        }
    }
}
