use bochi_ai_wire_meta::{is_valid_id, validate_label};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RequestCaptureSearchData {
    pub search: String,
    pub team: Option<String>,
    pub key: Option<String>,
    pub user_id: Option<String>,
    pub model: Option<String>,
    pub session_id: Option<String>,
    pub conversation_id: Option<String>,
    pub request_id: Option<String>,
    pub archived: Option<bool>,
    pub before: Option<RequestCaptureCursorData>,
    pub limit: u16,
}

impl Default for RequestCaptureSearchData {
    fn default() -> Self {
        Self {
            search: String::new(),
            team: None,
            key: None,
            user_id: None,
            model: None,
            session_id: None,
            conversation_id: None,
            request_id: None,
            archived: None,
            before: None,
            limit: 25,
        }
    }
}

impl RequestCaptureSearchData {
    pub fn is_valid(&self) -> bool {
        (1..=100).contains(&self.limit)
            && self.conversation_id.as_deref().is_none_or(|id| {
                id.len() == 64
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            })
            && self.before.is_none_or(|v| v.id > 0 && v.captured_at > 0)
            && (self.search.is_empty() || validate_label(&self.search).is_ok())
            && [
                &self.team,
                &self.key,
                &self.model,
                &self.session_id,
                &self.request_id,
            ]
            .into_iter()
            .all(|id| id.as_deref().is_none_or(is_valid_id))
            && self
                .user_id
                .as_deref()
                .is_none_or(|id| validate_label(id).is_ok())
            && (self.session_id.is_none() || (self.team.is_some() && self.key.is_some()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestCaptureCursorData {
    pub captured_at: i64,
    pub id: i64,
}
