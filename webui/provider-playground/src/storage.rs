use crate::Conversation;
use dioxus::{core::Task, prelude::*};
use gloo_timers::future::TimeoutFuture;
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};

const SLOT: &str = "bochi.playground.v1";

/// Shared gate allowing the console shell to halt playground writes immediately on session expiry.
#[derive(Clone, Debug)]
pub struct PersistenceGate(Rc<Cell<bool>>);

impl Default for PersistenceGate {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for PersistenceGate {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl PersistenceGate {
    pub fn new() -> Self {
        Self(Rc::new(Cell::new(true)))
    }

    pub fn is_enabled(&self) -> bool {
        self.0.get()
    }

    pub fn enable(&self) {
        self.0.set(true);
    }

    pub fn disable(&self) {
        self.0.set(false);
    }
}

fn is_persistence_allowed(gate: &PersistenceGate, enabled: bool) -> bool {
    gate.is_enabled() && enabled
}

fn is_checkpoint_allowed(gate: &PersistenceGate, enabled: Signal<bool>) -> bool {
    is_persistence_allowed(gate, enabled.try_peek().is_ok_and(|on| *on))
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

pub fn forget_saved_session() {
    if let Some(store) = storage() {
        let _ = store.remove_item(SLOT);
    }
}

fn restore(encoded: &str, owner: &str) -> Option<Conversation> {
    let mut chat: Conversation = serde_json::from_str(encoded).ok()?;
    if chat.owner != owner {
        return None;
    }
    let id = std::mem::take(&mut chat.key_id);
    chat.select_key(id);
    // Reload closes the browser connection. Keep received text and let the user send again.
    chat.stop();
    Some(chat)
}

pub(crate) fn load(owner: String) -> Conversation {
    let saved = storage().and_then(|store| store.get_item(SLOT).ok().flatten());
    if let Some(encoded) = saved {
        if let Some(chat) = restore(&encoded, &owner) {
            return chat;
        }
        forget_saved_session();
    }
    Conversation::new(owner)
}

fn save(chat: &Conversation) -> bool {
    storage().is_some_and(|store| {
        serde_json::to_string(chat).is_ok_and(|text| store.set_item(SLOT, &text).is_ok())
    })
}

/// Streaming and typing share a trailing checkpoint. A reload flushes the outstanding changes.
pub(crate) fn use_checkpoint(
    chat: Signal<Conversation>,
    enabled: Signal<bool>,
    gate: PersistenceGate,
    mut save_failed: Signal<bool>,
) -> Callback<()> {
    let flush_gate = gate.clone();
    let flush = use_callback(move |_| {
        if !is_checkpoint_allowed(&flush_gate, enabled) {
            return;
        }
        let Ok(snapshot) = chat.try_peek() else {
            return;
        };
        let failed = !save(&snapshot);
        if save_failed.try_peek().is_ok_and(|prev| *prev != failed) {
            save_failed.set(failed);
        }
    });
    let pending = use_hook(|| Rc::new(Cell::new(false)));
    let mut debounce = use_signal(|| None::<Task>);
    let effect_gate = gate.clone();
    let effect_pending = pending.clone();
    use_effect(move || {
        let _tracked = chat.read();
        if !is_checkpoint_allowed(&effect_gate, enabled) {
            if let Some(timer) = debounce.write().take() {
                timer.cancel();
            }
            effect_pending.set(false);
            return;
        }
        if !effect_pending.replace(true) {
            let pending = effect_pending.clone();
            let timer_gate = effect_gate.clone();
            let timer = spawn(async move {
                TimeoutFuture::new(250).await;
                pending.set(false);
                if let Ok(mut slot) = debounce.try_write() {
                    *slot = None;
                }
                if is_checkpoint_allowed(&timer_gate, enabled) {
                    flush.call(());
                }
            });
            debounce.set(Some(timer));
        }
    });
    let disable_pending = pending.clone();
    use_effect(move || {
        if !enabled() {
            if let Some(timer) = debounce.write().take() {
                timer.cancel();
            }
            disable_pending.set(false);
        }
    });
    use_drop(move || {
        if let Ok(mut slot) = debounce.try_write()
            && let Some(timer) = slot.take()
        {
            timer.cancel();
        }
        pending.set(false);
    });
    dioxus::core::use_hook_with_cleanup(
        move || {
            let pagehide_gate = gate.clone();
            let callback = Rc::new(Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                if is_checkpoint_allowed(&pagehide_gate, enabled) {
                    flush.call(());
                }
            }));
            if let Some(window) = web_sys::window() {
                let _ = window.add_event_listener_with_callback(
                    "pagehide",
                    callback.as_ref().as_ref().unchecked_ref(),
                );
            }
            callback
        },
        |callback| {
            if let Some(window) = web_sys::window() {
                let _ = window.remove_event_listener_with_callback(
                    "pagehide",
                    callback.as_ref().as_ref().unchecked_ref(),
                );
            }
        },
    );
    flush
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, RunState};

    #[test]
    fn restore_preserves_the_transcript_and_draft_and_stops_an_interrupted_reply() {
        let mut chat = Conversation::new("reader".into());
        chat.select_key("vk-catalog".into());
        chat.select_key("sk-example".into());
        chat.draft = "next turn".into();
        chat.messages = vec![Message::user("Hi".into()), Message::reply("test".into())];
        chat.state = RunState::Running;
        let saved = serde_json::to_string(&chat).unwrap();
        assert!(restore(&saved, "another account").is_none());
        let mut resumed = restore(&saved, "reader").unwrap();
        assert_eq!(resumed.id, chat.id);
        assert_eq!(resumed.key_id(), "vk-catalog");
        assert_eq!(resumed.draft, "next turn");
        assert_eq!(resumed.state, RunState::Stopped);
        assert!(resumed.messages[1].failed);
        resumed.messages[1].content = "partial".into();
        resumed.messages[1].failed = false;
        resumed.state = RunState::Running;
        let partial = restore(&serde_json::to_string(&resumed).unwrap(), "reader").unwrap();
        assert_eq!(partial.messages[1].content, "partial");
        assert!(!partial.messages[1].failed);
        resumed.start_new();
        assert_ne!(resumed.id, chat.id);
        assert!(resumed.messages.is_empty());
        assert!(resumed.draft.is_empty());
    }

    #[test]
    fn persistence_gate_blocks_saves_once_disabled_across_shared_handles() {
        let shell_gate = PersistenceGate::new();
        let provider_gate = shell_gate.clone();
        assert!(is_persistence_allowed(&provider_gate, true));
        assert!(!is_persistence_allowed(&provider_gate, false));
        shell_gate.disable();
        assert!(!provider_gate.is_enabled());
        assert!(!is_persistence_allowed(&provider_gate, true));
        shell_gate.enable();
        assert!(is_persistence_allowed(&provider_gate, true));
    }
}
