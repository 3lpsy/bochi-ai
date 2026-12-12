use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_overlay::ConfirmModal;
use dioxus::prelude::*;

/// The pool a delete acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub name: String,
    pub version: i64,
}

/// Confirms and deletes a pool. `ondone` fires after it is gone, `onclose` always.
#[component]
pub(crate) fn DeletePool(
    target: Target,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    // A refused delete names what still uses the record; the modal stays open to say so.
    let mut blocked = use_signal(|| None::<String>);
    let (id, version) = (target.id.clone(), target.version);
    let run = move |_| {
        let id = id.clone();
        async move {
            busy.set(true);
            let result = pools::remove(&id, version).await;
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success("Pool deleted");
                    ondone.call(());
                }
                Err(ApiError::InUse(message)) => return blocked.set(Some(message)),
                Err(error) => toaster.error(error.to_string()),
            }
            onclose.call(());
        }
    };
    rsx! {
        ConfirmModal {
            title: "Delete {target.name}?",
            body: blocked().unwrap_or_else(|| "The pool goes away; its accounts stay. A pool that models still target cannot be deleted.".to_owned()),
            confirm: "Delete pool",
            danger: true,
            busy: busy() || blocked().is_some(),
            typed: Some(target.id.clone()),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}
