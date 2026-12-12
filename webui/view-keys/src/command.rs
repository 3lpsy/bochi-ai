use bochi_ai_webui_client_records::keys;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::{ConfirmModal, SecretModal};
use bochi_ai_wire_keys::native::VirtualKeyEditFields;
use dioxus::prelude::*;

/// A lifecycle action on one key, confirmed in a modal before it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Rotate,
    Disable,
    Enable,
    Revoke,
}

/// The key a command acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub alias: String,
    pub version: i64,
}

impl Command {
    fn title(self, alias: &str) -> String {
        match self {
            Self::Rotate => format!("Rotate {alias}?"),
            Self::Disable => format!("Disable {alias}?"),
            Self::Enable => format!("Enable {alias}?"),
            Self::Revoke => format!("Revoke {alias}?"),
        }
    }
    const fn body(self) -> &'static str {
        match self {
            Self::Rotate => {
                "A new secret replaces the current one now. Apps using the old secret fail until they switch."
            }
            Self::Disable => {
                "The gateway refuses requests with this key until you enable it. Nothing is deleted."
            }
            Self::Enable => "The gateway accepts requests with this key again.",
            Self::Revoke => {
                "Revoking is permanent. The key stops working now and cannot be enabled again."
            }
        }
    }
    const fn verb(self) -> &'static str {
        match self {
            Self::Rotate => "Rotate key",
            Self::Disable => "Disable key",
            Self::Enable => "Enable key",
            Self::Revoke => "Revoke key",
        }
    }
    const fn done(self) -> &'static str {
        match self {
            Self::Rotate => "Virtual key rotated",
            Self::Disable => "Virtual key disabled",
            Self::Enable => "Virtual key enabled",
            Self::Revoke => "Virtual key revoked",
        }
    }
}

/// Runs `command` on `target` after confirmation. A rotation shows the new secret once and defers
/// `ondone` until that modal closes so a reload cannot drop the one-time secret.
#[component]
pub(crate) fn KeyCommand(
    target: Target,
    command: Command,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    let mut secret = use_signal(|| None::<String>);
    if let Some(value) = secret() {
        return rsx! {
            SecretModal {
                title: "New secret for {target.alias}",
                snippet: super::snippet::curl(&value),
                secret: value,
                ondone: move |_| {
                    ondone.call(());
                    onclose.call(());
                },
            }
        };
    }
    let alias = target.alias.clone();
    let run = move |_| {
        let target = target.clone();
        async move {
            if *busy.peek() {
                return;
            }
            busy.set(true);
            let result = match command {
                Command::Rotate => keys::rotate(&target.id, target.version)
                    .await
                    .map(|issued| secret.set(Some(issued.secret))),
                Command::Disable | Command::Enable => {
                    let mut patch = VirtualKeyEditFields::default();
                    patch.options.blocked = Some(command == Command::Disable);
                    keys::update(&target.id, target.version, patch)
                        .await
                        .map(drop)
                }
                Command::Revoke => keys::revoke(&target.id, target.version).await.map(drop),
            };
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(command.done());
                    if command != Command::Rotate {
                        ondone.call(());
                        onclose.call(());
                    }
                }
                Err(error) => {
                    toaster.error(error.to_string());
                    onclose.call(());
                }
            }
        }
    };
    rsx! {
        ConfirmModal {
            title: command.title(&alias),
            body: command.body().to_string(),
            confirm: command.verb().to_string(),
            danger: command == Command::Revoke,
            busy: busy(),
            typed: (command == Command::Revoke).then(|| alias.clone()),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
