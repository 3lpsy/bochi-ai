use bochi_ai_webui_client_records::users;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_wire_directory::native::UserEditData;
use dioxus::prelude::*;

/// The user a disable or enable acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub disabled: bool,
}

/// Disables an active user or enables a disabled one after confirmation.
#[component]
pub(crate) fn Toggle(
    target: Target,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let enable = target.disabled;
    let name = target.name.clone();
    let run = move |_| {
        let target = target.clone();
        async move {
            if *busy.peek() {
                return;
            }
            busy.set(true);
            let result = if enable {
                let edit = UserEditData {
                    disabled: Some(false),
                    ..Default::default()
                };
                users::update(&target.id, target.version, edit)
                    .await
                    .map(drop)
            } else {
                users::disable(&target.id, target.version).await
            };
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(if enable {
                        "User enabled"
                    } else {
                        "User disabled"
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
            title: if enable { format!("Enable {name}?") } else { format!("Disable {name}?") },
            body: if enable {
                "They can sign in to the console again.".to_string()
            } else {
                "They cannot sign in until you enable them. Their team and keys are kept.".to_string()
            },
            confirm: if enable { "Enable user" } else { "Disable user" },
            busy: busy(),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
