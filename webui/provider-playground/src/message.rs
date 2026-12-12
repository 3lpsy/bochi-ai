use serde::{Deserialize, Serialize};
/// Who said a line of the conversation. The system prompt is kept apart, in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub const fn wire(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::User => "You",
            Self::Assistant => "Assistant",
        }
    }
}

/// One turn of the transcript. A failed reply holds the error and is not sent back as history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub failed: bool,
    /// The model that answered, so a transcript that switched models stays readable.
    pub model: Option<String>,
    /// The gateway's ID for the reply's request, once the gateway answers.
    pub request_id: Option<String>,
}

impl Message {
    pub fn user(content: String) -> Self {
        Self {
            role: Role::User,
            content,
            failed: false,
            model: None,
            request_id: None,
        }
    }
    pub fn reply(model: String) -> Self {
        Self {
            role: Role::Assistant,
            content: String::new(),
            failed: false,
            model: Some(model),
            request_id: None,
        }
    }
}

/// Appends a streamed delta, capped at 1 MiB per message so a runaway stream cannot exhaust memory.
pub fn append(buf: &mut String, text: &str) {
    const CAP: usize = 1_048_576;
    if buf.len() < CAP {
        let limit = text.floor_char_boundary((CAP - buf.len()).min(text.len()));
        buf.push_str(&text[..limit]);
    }
}
