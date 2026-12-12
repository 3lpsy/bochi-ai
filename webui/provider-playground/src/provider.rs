use crate::{
    Checked, Conversation, Message, RunState, message::append, storage, storage::PersistenceGate,
};
use bochi_ai_webui_client_playground::chat;
use bochi_ai_webui_kit_core::now;
use dioxus::{core::Task, prelude::*};

#[derive(Clone, Copy, PartialEq)]
pub struct PlaygroundSession {
    pub conversation: Signal<Conversation>,
    pub save_failed: Signal<bool>,
    pub send: Callback<Checked>,
    pub stop: Callback<()>,
    pub start_new: Callback<()>,
    pub sign_out: Callback<()>,
}

/// Owns requests above the route outlet. Switching accounts unmounts this keyed provider.
#[component]
pub fn PlaygroundProvider(
    owner: String,
    #[props(default)] gate: PersistenceGate,
    children: Element,
) -> Element {
    let mut conversation = use_signal(move || storage::load(owner));
    let mut enabled = use_signal(|| true);
    let save_failed = use_signal(|| false);
    let flush = storage::use_checkpoint(conversation, enabled, gate.clone(), save_failed);
    let mut task = use_signal(|| None::<Task>);
    use_drop(move || {
        if let Ok(mut slot) = task.try_write()
            && let Some(pending) = slot.take()
        {
            pending.cancel();
        }
    });
    let send_gate = gate.clone();
    let send = use_callback(move |params: Checked| {
        if !send_gate.is_enabled() {
            return;
        }
        let (model, key, id, body) = {
            let mut s = conversation.write();
            if task.peek().is_some()
                || s.model.is_empty()
                || s.key_id.is_empty()
                || s.draft.trim().is_empty()
            {
                return;
            }
            let model = s.model.clone();
            let request = (
                model.clone(),
                s.key_id.clone(),
                s.id.to_string(),
                s.body(params),
            );
            let draft = std::mem::take(&mut s.draft);
            s.messages.push(Message::user(draft.trim().to_owned()));
            s.messages.push(Message::reply(model));
            s.state = RunState::Running;
            s.elapsed_ms = None;
            request
        };
        flush.call(());
        let started = now();
        let stream_gate = send_gate.clone();
        let done_gate = send_gate.clone();
        let pending = spawn(async move {
            let result = chat(&model, &key, &body, Some(&id), move |delta| {
                if !stream_gate.is_enabled() {
                    return;
                }
                if let Some(last) = conversation.write().messages.last_mut() {
                    append(&mut last.content, delta);
                }
            })
            .await;
            if !done_gate.is_enabled() {
                if let Ok(mut slot) = task.try_write() {
                    *slot = None;
                }
                return;
            }
            {
                let mut s = conversation.write();
                if let Some(last) = s.messages.last_mut() {
                    match &result {
                        Ok(id) => last.request_id.clone_from(id),
                        Err(error) => {
                            record_failure(last, &error.to_string(), error.request_id.clone());
                        }
                    }
                }
                s.elapsed_ms = Some((now() - started).num_milliseconds());
                s.state = if result.is_ok() {
                    RunState::Completed
                } else {
                    RunState::Failed
                };
            }
            task.set(None);
            flush.call(());
        });
        task.set(Some(pending));
    });
    let stop = use_callback(move |_| {
        if let Some(pending) = task.write().take() {
            pending.cancel();
        }
        conversation.write().stop();
        flush.call(());
    });
    let start_new = use_callback(move |_| {
        if let Some(pending) = task.write().take() {
            pending.cancel();
        }
        conversation.write().start_new();
        storage::forget_saved_session();
        flush.call(());
    });
    let sign_out = use_callback(move |_| {
        enabled.set(false);
        gate.disable();
        if let Some(pending) = task.write().take() {
            pending.cancel();
        }
        storage::forget_saved_session();
    });
    use_context_provider(|| PlaygroundSession {
        conversation,
        save_failed,
        send,
        stop,
        start_new,
        sign_out,
    });
    children
}

/// Records a turn error while keeping already-streamed partial text and any request ID.
fn record_failure(last: &mut Message, error: &str, request_id: Option<String>) {
    last.failed = true;
    if last.request_id.is_none() {
        last.request_id = request_id;
    }
    if last.content.is_empty() {
        last.content = error.to_owned();
    } else {
        append(&mut last.content, "\n\nError: ");
        append(&mut last.content, error);
    }
}

#[cfg(test)]
mod tests {
    use super::record_failure;
    use crate::Message;

    #[test]
    fn failure_preserves_partial_stream_and_request_id() {
        let mut partial = Message::reply("m".into());
        partial.content = "Hello so far".into();
        record_failure(&mut partial, "stream closed", Some("req-1".into()));
        assert!(partial.failed);
        assert_eq!(partial.request_id.as_deref(), Some("req-1"));
        assert_eq!(partial.content, "Hello so far\n\nError: stream closed");

        let mut empty = Message::reply("m".into());
        record_failure(&mut empty, "Unauthorized", None);
        assert!(empty.failed);
        assert_eq!(empty.content, "Unauthorized");
    }
}
