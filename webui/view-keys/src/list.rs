use super::table::{KeyBrowser, KeyScope};
use bochi_ai_webui_kit_core::{Icon, IconName, PageHeader};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/keys`: every virtual key with its team, status, secret hint, spend, last use and expiry.
#[component]
pub(crate) fn KeyList() -> Element {
    rsx! {
        PageHeader {
            title: "Virtual keys",
            subtitle: "Keys let apps call models through the gateway with their own grants and limits.",
            actions: rsx! {
                Link { class: "button primary", to: Resource::Keys.create(),
                    Icon { name: IconName::Plus }
                    "Create virtual key"
                }
            },
        }
        KeyBrowser { scope: KeyScope::default(), team_filter: true }
    }
}
