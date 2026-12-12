use bochi_ai_webui_kit_core::Tone;
use serde::{Deserialize, Serialize};

/// Where the latest turn stands, shown as the chat panel's badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunState {
    Idle,
    Running,
    Completed,
    Failed,
    Stopped,
}

impl RunState {
    pub fn badge(self) -> (Tone, &'static str) {
        match self {
            Self::Idle => (Tone::Neutral, "Ready"),
            Self::Running => (Tone::Warn, "Running"),
            Self::Completed => (Tone::Good, "Completed"),
            Self::Failed => (Tone::Bad, "Failed"),
            Self::Stopped => (Tone::Neutral, "Stopped"),
        }
    }
}
