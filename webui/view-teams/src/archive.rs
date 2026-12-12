use bochi_ai_webui_client_records::teams;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_wire_directory::native::{TeamEditData, TeamOptionsData};
use dioxus::prelude::*;

/// The team an archive or restore acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub archived: bool,
}

/// Archives an active team or restores an archived one after confirmation.
#[component]
pub(crate) fn Archive(
    target: Target,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let restore = target.archived;
    let name = target.name.clone();
    let run = move |_| {
        let target = target.clone();
        async move {
            if *busy.peek() {
                return;
            }
            busy.set(true);
            let result = if restore {
                let edit = TeamEditData {
                    models: None,
                    options: TeamOptionsData {
                        blocked: Some(false),
                        ..Default::default()
                    },
                };
                teams::update(&target.id, target.version, edit)
                    .await
                    .map(drop)
            } else {
                teams::archive(&target.id, target.version).await
            };
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(if restore {
                        "Team restored"
                    } else {
                        "Team archived"
                    });
                    ondone.call(());
                }
                Err(error) => toaster.error(error.to_string()),
            }
            onclose.call(());
        }
    };
    rsx! {
        ConfirmModal {
            title: if restore { format!("Restore {name}?") } else { format!("Archive {name}?") },
            body: if restore {
                "The team's keys work again, within their own status and limits.".to_string()
            } else {
                "The team's keys stop working until you restore it. Members, keys and history are kept.".to_string()
            },
            confirm: if restore { "Restore team" } else { "Archive team" },
            busy: busy(),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
