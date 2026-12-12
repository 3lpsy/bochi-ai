use crate::message::{Message, Role};
use crate::params::{Checked, Params};
use crate::payload::chat_body;
use crate::run::RunState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// One signed-in user's chat in this browser tab. The key picker supplies a catalog ID.
#[derive(Serialize, Deserialize)]
pub struct Conversation {
    pub(crate) owner: String,
    pub(crate) id: Uuid,
    pub model: String,
    pub(crate) key_id: String,
    pub system: String,
    pub params: Params,
    pub streaming: bool,
    pub draft: String,
    pub messages: Vec<Message>,
    pub state: RunState,
    pub elapsed_ms: Option<i64>,
}

impl Conversation {
    pub(crate) fn new(owner: String) -> Self {
        Self {
            owner,
            id: Uuid::new_v4(),
            model: String::new(),
            key_id: String::new(),
            system: String::new(),
            params: Params::default(),
            streaming: true,
            draft: String::new(),
            messages: Vec::new(),
            state: RunState::Idle,
            elapsed_ms: None,
        }
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn select_key(&mut self, id: String) {
        if id.is_empty() || (id.starts_with("vk-") && bochi_ai_wire_meta::is_valid_id(&id)) {
            self.key_id = id;
        }
    }

    pub fn body(&self, params: Checked) -> Value {
        chat_body(
            &self.model,
            &self.system,
            &self.messages,
            Some(self.draft.trim()),
            params,
            self.streaming,
        )
    }

    pub(crate) fn stop(&mut self) {
        if self.state != RunState::Running {
            return;
        }
        if let Some(last) = self.messages.last_mut()
            && last.role == Role::Assistant
            && last.content.is_empty()
        {
            last.failed = true;
            last.content = "Stopped before a reply.".into();
        }
        self.state = RunState::Stopped;
    }

    pub(crate) fn start_new(&mut self) {
        let mut next = Self::new(self.owner.clone());
        next.model = std::mem::take(&mut self.model);
        next.key_id = std::mem::take(&mut self.key_id);
        *self = next;
    }
}
