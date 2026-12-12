use bochi_ai_webui_client_records::models;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_wire_meta::RecordUpdateData;
use bochi_ai_wire_models::ModelDeploymentConfigData;
use dioxus::prelude::*;

/// A model action that needs a confirmation or a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Enable,
    Disable,
    Delete,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub version: i64,
    pub model: ModelDeploymentConfigData,
}

/// Confirms and runs a command, then reports it; `ondone` reloads the caller's data.
#[component]
pub(crate) fn ModelCommand(
    target: Target,
    command: Command,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let (title, body, confirm, danger) = match command {
        Command::Disable => (
            "Pause this model?",
            format!(
                "Requests for {} fail until you resume it. Keys and grants stay.",
                target.id
            ),
            "Pause",
            false,
        ),
        Command::Enable => (
            "Resume this model?",
            format!("Keys granted {} can call it again.", target.id),
            "Resume",
            false,
        ),
        Command::Delete => (
            "Delete this model?",
            format!(
                "Clients calling {} get an unknown model error. Usage history stays.",
                target.id
            ),
            "Delete model",
            true,
        ),
    };
    let run = {
        let target = target.clone();
        move |_| {
            let target = target.clone();
            async move {
                if *busy.peek() {
                    return;
                }
                busy.set(true);
                let result = match command {
                    Command::Delete => models::remove(&target.id, target.version).await,
                    Command::Enable | Command::Disable => {
                        let mut data = target.model.clone();
                        data.enabled = command == Command::Enable;
                        models::update(
                            &target.id,
                            &RecordUpdateData {
                                version: target.version,
                                data,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                };
                busy.set(false);
                match result {
                    Ok(()) => {
                        toaster.success(match command {
                            Command::Delete => "Model deleted",
                            Command::Enable => "Model resumed",
                            Command::Disable => "Model paused",
                        });
                        onclose.call(());
                        ondone.call(());
                    }
                    Err(error) => toaster.error(error.to_string()),
                }
            }
        }
    };
    rsx! {
        ConfirmModal {
            title,
            body,
            confirm,
            danger,
            busy: busy(),
            typed: if command == Command::Delete { Some(target.id.clone()) } else { None },
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
