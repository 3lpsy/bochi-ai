use super::account::Account;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::subscriptions;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use bochi_ai_wire_meta::RecordUpdateData;
use dioxus::prelude::*;

/// An action on one account. Pause and Delete ask first; the rest run at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Pause,
    Resume,
    Refresh,
    CheckQuota,
    Delete,
}

impl Command {
    const fn needs_confirm(self) -> bool {
        matches!(self, Self::Pause | Self::Delete)
    }
    const fn done(self) -> &'static str {
        match self {
            Self::Pause => "Subscription paused",
            Self::Resume => "Subscription resumed",
            Self::Refresh => "Credential refreshed",
            Self::CheckQuota => "Quota checked",
            Self::Delete => "Subscription deleted",
        }
    }
}

async fn set_enabled(id: &str, enabled: bool) -> Result<(), ApiError> {
    let mut record = subscriptions::get(id).await?;
    record.data.enabled = enabled;
    let update = RecordUpdateData {
        version: record.version,
        data: record.data,
    };
    subscriptions::update(id, &update).await.map(|_| ())
}

async fn run(command: Command, account: &Account) -> Result<(), ApiError> {
    match command {
        Command::Pause => set_enabled(&account.id, false).await,
        Command::Resume => set_enabled(&account.id, true).await,
        Command::Refresh => subscriptions::refresh(&account.id).await.map(|_| ()),
        Command::CheckQuota => subscriptions::check_quota(&account.id).await.map(|_| ()),
        Command::Delete => subscriptions::remove(&account.id, account.version).await,
    }
}

/// Runs `command`, confirming first where it stops routing or deletes.
/// `onclose` fires when the operator backs out or it finishes; `ondone` after a change lands.
#[component]
pub(crate) fn AccountCommand(
    account: Account,
    command: Command,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    // A refused delete names what still uses the account; the modal stays open to say so.
    let mut blocked = use_signal(|| None::<String>);
    let target = account.clone();
    let execute = move || {
        let account = target.clone();
        spawn(async move {
            if *busy.peek() {
                return;
            }
            busy.set(true);
            let result = run(command, &account).await;
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success(command.done());
                    ondone.call(());
                }
                Err(ApiError::InUse(message)) => return blocked.set(Some(message)),
                Err(error) => toaster.error(error.to_string()),
            }
            onclose.call(());
        });
    };
    let immediate = execute.clone();
    use_hook(move || {
        if !command.needs_confirm() {
            immediate();
        }
    });
    if !command.needs_confirm() {
        return rsx! {};
    }
    let name = account.name.clone();
    let (title, body, verb) = match command {
        Command::Delete => (
            format!("Delete {name}?"),
            "Bochi forgets this account and its stored credential. The subscription itself stays with the provider.",
            "Delete subscription",
        ),
        _ => (
            format!("Pause {name}?"),
            "Pools stop routing to this account until you resume it. Its credential stays stored.",
            "Pause routing",
        ),
    };
    let body = blocked().unwrap_or_else(|| body.to_owned());
    rsx! {
        ConfirmModal {
            title,
            body,
            confirm: verb,
            danger: command == Command::Delete,
            busy: busy() || blocked().is_some(),
            typed: (command == Command::Delete).then(|| name.clone()),
            onconfirm: move |_| execute(),
            oncancel: move |_| onclose.call(()),
        }
    }
}
