use super::stream::{is_streaming, read_events, send};
use bochi_ai_webui_client::ApiError;
use serde_json::Value;
use std::fmt;

/// A chat turn failure paired with the gateway's `x-request-id` when headers already arrived.
#[derive(Debug)]
pub struct ChatError {
    pub error: ApiError,
    pub request_id: Option<String>,
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for ChatError {}

/// One Chat Completions turn: emits the reply's text, streamed or whole, and returns the
/// gateway's request ID so the turn can link to its request log entry.
pub async fn chat(
    model: &str,
    key: &str,
    body: &Value,
    session: Option<&str>,
    mut emit: impl FnMut(&str),
) -> Result<Option<String>, ChatError> {
    let response = send(model, key, "/v1/chat/completions", body, session)
        .await
        .map_err(|error| ChatError {
            error,
            request_id: None,
        })?;
    let id = response
        .header("x-request-id")
        .filter(|v| v.len() <= 128)
        .map(str::to_owned);
    if is_streaming(body) {
        return read_events(response, emit)
            .await
            .map(|()| id.clone())
            .map_err(|error| ChatError {
                error,
                request_id: id,
            });
    }
    let data: Value = response.json().await.map_err(|error| ChatError {
        error,
        request_id: id.clone(),
    })?;
    let text = reply_text(&data).ok_or_else(|| ChatError {
        error: ApiError::Invalid,
        request_id: id.clone(),
    })?;
    emit(text);
    Ok(id)
}

/// The assistant text of a non-streamed reply; an empty reply with tool calls shows them.
fn reply_text(data: &Value) -> Option<&str> {
    let message = data.pointer("/choices/0/message")?;
    let has_tools = message
        .get("tool_calls")
        .is_some_and(|value| !value.is_null() && !value.as_array().is_some_and(Vec::is_empty));
    match message.get("content").and_then(Value::as_str) {
        Some(text) if !text.is_empty() || !has_tools => Some(text),
        _ if has_tools => Some("(The model asked to call a tool.)"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::reply_text;
    use serde_json::json;

    #[test]
    fn the_reply_text_comes_from_the_first_choice() {
        let data = json!({"choices":[{"message":{"role":"assistant","content":"Hi"}}]});
        assert_eq!(reply_text(&data), Some("Hi"));
        let with_tools = json!({"choices":[{"message":{"role":"assistant","content":null,"tool_calls":[{"id":"1"}]}}]});
        assert!(reply_text(&with_tools).is_some());
        let empty_tools =
            json!({"choices":[{"message":{"role":"assistant","content":null,"tool_calls":[]}}]});
        assert_eq!(reply_text(&empty_tools), None);
        let null_tools =
            json!({"choices":[{"message":{"role":"assistant","content":null,"tool_calls":null}}]});
        assert_eq!(reply_text(&null_tools), None);
        assert_eq!(reply_text(&json!({"error":"x"})), None);
    }
}
