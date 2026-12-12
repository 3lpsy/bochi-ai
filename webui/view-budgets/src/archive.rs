use bochi_ai_webui_client_records::budgets;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_wire_directory::native::BudgetEditData;
use dioxus::prelude::*;

/// The budget an archive or restore acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub archived: bool,
}

/// Archives an active budget or restores an archived one after confirmation.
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
                let edit = BudgetEditData {
                    archived: Some(false),
                    ..Default::default()
                };
                budgets::update(&target.id, target.version, edit)
                    .await
                    .map(drop)
            } else {
                budgets::archive(&target.id, target.version).await
            };
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(if restore {
                        "Budget restored"
                    } else {
                        "Budget archived"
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
                "Keys and teams that cite it are capped by it again.".to_string()
            } else {
                "The gateway refuses requests from keys and teams that still cite an archived budget. Move them to another budget first.".to_string()
            },
            confirm: if restore { "Restore budget" } else { "Archive budget" },
            busy: busy(),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
