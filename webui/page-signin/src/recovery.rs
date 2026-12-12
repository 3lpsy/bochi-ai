use bochi_ai_webui_kit_core::PageTitle;
use dioxus::prelude::*;

/// `/signin/recovery`: the bootstrap token as a break-glass sign-in when OIDC is down.
#[component]
pub fn Recovery() -> Element {
    rsx! {
        PageTitle { text: "Recovery sign-in" }
        main { class: "auth",
            div { class: "auth-card",
                super::signin::Brand {}
                h1 { "Recovery sign-in" }
                p { class: "muted",
                    "For when OIDC sign-in is unavailable. The session lasts 15 minutes."
                }
                super::bootstrap::BootstrapForm { submit: "Sign in", next: super::next::requested() }
                Link { class: "auth-quiet", to: bochi_ai_webui_paths::sign_in(super::next::requested().as_deref()), "Back to sign-in" }
            }
        }
    }
}
