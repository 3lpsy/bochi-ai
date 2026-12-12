use bochi_ai_webui_kit_core::{Icon, IconName, copy_text, use_toaster};
use dioxus::prelude::*;

/// The provider's sign-in link: open it here, or copy it to a browser where you are signed in.
#[component]
pub(crate) fn SignInLink(url: String, onopen: Option<EventHandler<()>>) -> Element {
    let toaster = use_toaster();
    // Only an https link can be the provider's page; anything else is not opened.
    if !url.starts_with("https://") {
        return rsx! { p { class: "field-error", "The gateway returned an unusable sign-in link." } };
    }
    let copied = url.clone();
    rsx! {
        div { class: "signin-link",
            a { class: "button primary", href: "{url}", target: "_blank", rel: "noopener noreferrer",
                onclick: move |_| if let Some(handler) = onopen { handler.call(()) },
                Icon { name: IconName::External } "Open sign-in"
            }
            button { r#type: "button", class: "button",
                onclick: move |_| {
                    let url = copied.clone();
                    spawn(async move {
                        if copy_text(&url).await {
                            toaster.success("Sign-in link copied");
                        }
                    });
                    if let Some(handler) = onopen { handler.call(()) }
                },
                Icon { name: IconName::Copy } "Copy link"
            }
        }
    }
}
