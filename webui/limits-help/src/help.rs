use bochi_ai_webui_kit_core::Disclosure;
use dioxus::prelude::*;

/// The four ways spend and traffic are capped, as the operator meets them in the console.
const CONCEPTS: [(&str, &str); 4] = [
    (
        "Monthly limit",
        "A dollar cap on one key or one team. A team's limit counts every key in it. Resets on the 1st (UTC).",
    ),
    (
        "Budget",
        "A named cap you reuse across keys and teams, with an optional alert amount. Each key or team it is attached to is capped on its own.",
    ),
    (
        "Policy",
        "A team's per-minute limits on requests, tokens and requests in flight. Over a limit the caller gets HTTP 429.",
    ),
    (
        "Quota",
        "What a subscription account has left at its provider. The provider sets it; the gateway only reads it.",
    ),
];

/// A collapsed "How limits fit together" block for every form that sets a limit.
#[component]
pub fn LimitsHelp(#[props(default)] open: bool) -> Element {
    rsx! {
        Disclosure { title: "How limits fit together", class: "limits-help", open,
            dl {
                for (term, text) in CONCEPTS {
                    div { key: "{term}", dt { "{term}" } dd { "{text}" } }
                }
            }
            p { class: "muted", "When a monthly limit and a budget both apply, the lower one stops the key first." }
        }
    }
}
