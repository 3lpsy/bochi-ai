use super::labels::is_subscription;
use bochi_ai_webui_kit_core::Chip;
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_providers::{ProviderAuthStyle, ProviderCatalogEntryData};
use dioxus::prelude::*;

/// The catalog as tiles. A subscription tile goes to the connect wizard, which creates the
/// provider and its account in one sign-in; the rest open the form prefilled.
#[component]
pub(crate) fn Tiles(
    entries: Vec<ProviderCatalogEntryData>,
    onpick: Option<EventHandler<ProviderCatalogEntryData>>,
    /// Leaves out subscriptions, which a model reaches only through a pool.
    #[props(default)]
    direct_only: bool,
) -> Element {
    let (subscriptions, others): (Vec<_>, Vec<_>) =
        entries.into_iter().partition(|e| is_subscription(e.kind));
    rsx! {
        if !direct_only {
            h2 { class: "tile-group", "Subscriptions" }
            p { class: "tile-group-note", "Sign in with a plan you already pay for. No API key needed." }
            div { class: "tile-grid",
                for entry in subscriptions {
                    Link { key: "{entry.id}", class: "tile", to: with_query(&Resource::Subscriptions.create(), &[("kind", entry.kind.name())]),
                        TileBody { entry: entry.clone() }
                    }
                }
            }
        }
        h2 { class: "tile-group", "APIs and servers" }
        p { class: "tile-group-note", "Pay per token with an API key, or point at your own OpenAI-compatible server." }
        div { class: "tile-grid",
            for entry in others {
                if let Some(onpick) = onpick {
                    button { key: "{entry.id}", class: "tile", r#type: "button",
                        onclick: { let entry = entry.clone(); move |_| onpick.call(entry.clone()) },
                        TileBody { entry: entry.clone() }
                    }
                } else {
                    Link { key: "{entry.id}", class: "tile", to: Resource::Providers.create_from(&entry.id),
                        TileBody { entry: entry.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn TileBody(entry: ProviderCatalogEntryData) -> Element {
    let label = match entry.auth_style {
        ProviderAuthStyle::Subscription => "Sign in",
        ProviderAuthStyle::ApiKey => "API key",
        ProviderAuthStyle::None => "No credential",
    };
    rsx! {
        span { class: "tile-head",
            span { class: "tile-title", "{entry.name}" }
            Chip { label }
        }
        span { class: "tile-body", "{entry.description}" }
        span { class: "tile-meta",
            if let Some(url) = &entry.base_url { code { "{url}" } }
            if entry.metered { span { "Metered" } }
        }
    }
}
