use bochi_ai_webui_client_records::policies;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use dioxus::prelude::*;

/// What a delete acts on: the policy's ID, its team's name and the version it was read at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub team: String,
    pub version: i64,
}

/// Confirms and deletes a policy; the team then runs on the gateway defaults.
#[component]
pub(crate) fn DeletePolicy(
    target: Target,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let id = target.id.clone();
    let version = target.version;
    rsx! {
        ConfirmModal {
            title: "Delete policy",
            body: "{target.team} goes back to the gateway's default limits.",
            confirm: "Delete policy",
            danger: true,
            busy: busy(),
            oncancel: move |_| onclose.call(()),
            onconfirm: move |_| {
                let id = id.clone();
                async move {
                    busy.set(true);
                    let result = policies::remove(&id, version).await;
                    busy.set(false);
                    match result {
                        Ok(()) => {
                            toaster.success("Policy deleted");
                            onclose.call(());
                            ondone.call(());
                        }
                        Err(error) => toaster.error(error.to_string()),
                    }
                }
            },
        }
    }
}
