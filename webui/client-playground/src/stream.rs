use bochi_ai_webui_client::{ApiError, ApiStream, Method, segment, send_stream};
use serde_json::Value;

/// Sends `body` to `endpoint` through the playground route as the key `key`.
pub(crate) async fn send(
    model: &str,
    key: &str,
    endpoint: &str,
    body: &Value,
    session: Option<&str>,
) -> Result<ApiStream, ApiError> {
    let path = format!("/api/admin/playground/{}", segment(model));
    let mut headers = vec![("x-bochi-key-id", key), ("x-bochi-endpoint", endpoint)];
    if let Some(session) = session {
        headers.push(("x-bochi-session", session));
    }
    send_stream(Method::Post, &path, Some(body), None, &headers).await
}

pub(crate) fn is_streaming(body: &Value) -> bool {
    body.get("stream").and_then(Value::as_bool).unwrap_or(false)
}

/// Runs one request and emits the raw JSON, or each text delta when `body` streams.
pub async fn complete(
    model: &str,
    key: &str,
    endpoint: &str,
    body: &Value,
    mut emit: impl FnMut(&str),
) -> Result<(), ApiError> {
    let response = send(model, key, endpoint, body, None).await?;
    if !is_streaming(body) {
        let data: Value = response.json().await?;
        emit(&serde_json::to_string_pretty(&data).map_err(|_| ApiError::Invalid)?);
        return Ok(());
    }
    read_events(response, emit).await
}

enum LineAction {
    Continue,
    Done,
}

fn process_line(line: &str, emit: &mut impl FnMut(&str)) -> Result<LineAction, ApiError> {
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(LineAction::Continue);
    };
    let data = data.trim();
    if data.is_empty() {
        return Ok(LineAction::Continue);
    }
    if data == "[DONE]" {
        return Ok(LineAction::Done);
    }
    let event: Value = serde_json::from_str(data).map_err(|_| ApiError::Invalid)?;
    let kind = event["type"].as_str().unwrap_or_default();
    if matches!(kind, "response.completed" | "message_stop") {
        return Ok(LineAction::Done);
    }
    if matches!(kind, "response.failed" | "response.incomplete" | "error") {
        return Err(ApiError::Rejected(
            502,
            "The upstream ended the stream before completion.".into(),
        ));
    }
    if event.get("error").is_some_and(|value| !value.is_null()) {
        return Err(ApiError::Rejected(
            502,
            "Upstream stream ended with an error.".into(),
        ));
    }
    let chunk = [
        event.pointer("/choices/0/delta/content"),
        event.pointer("/choices/0/text"),
        event.pointer("/delta/text"),
        event.pointer("/delta/partial_json"),
        event.get("delta"),
    ]
    .into_iter()
    .find_map(|value| value.and_then(Value::as_str))
    .filter(|text| !text.is_empty());
    if let Some(text) = chunk {
        emit(text);
    } else if let Some(calls) = event
        .pointer("/choices/0/delta/tool_calls")
        .filter(|value| !value.is_null() && !value.as_array().is_some_and(Vec::is_empty))
    {
        emit(&calls.to_string());
    }
    Ok(LineAction::Continue)
}

/// Reads a server-sent event stream and emits each text delta until the completion event.
pub(crate) async fn read_events(
    mut response: ApiStream,
    mut emit: impl FnMut(&str),
) -> Result<(), ApiError> {
    let mut lines = Vec::new();
    while let Some(chunk) = response.next_chunk().await? {
        for ch in chunk {
            if ch != b'\n' {
                if lines.len() >= 1_048_576 {
                    return Err(ApiError::Invalid);
                }
                lines.push(ch);
                continue;
            }
            let line = std::str::from_utf8(&lines).map_err(|_| ApiError::Invalid)?;
            if matches!(process_line(line, &mut emit)?, LineAction::Done) {
                return Ok(());
            }
            lines.clear();
        }
    }
    if !lines.is_empty() {
        let line = std::str::from_utf8(&lines).map_err(|_| ApiError::Invalid)?;
        if matches!(process_line(line, &mut emit)?, LineAction::Done) {
            return Ok(());
        }
    }
    Err(ApiError::Rejected(
        502,
        "Upstream closed the stream before completion.".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::read_events;
    use bochi_ai_webui_client::{ApiError, ApiStream};
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn run<F: Future>(future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        match pin!(future).poll(&mut cx) {
            Poll::Ready(out) => out,
            Poll::Pending => panic!("buffered stream yielded pending"),
        }
    }

    fn feed(sse: &str) -> Result<String, ApiError> {
        let stream = ApiStream::buffered(200, Vec::new(), sse.as_bytes().to_vec());
        let mut out = String::new();
        run(read_events(stream, |delta| out.push_str(delta)))?;
        Ok(out)
    }

    #[test]
    fn skips_empty_data_null_fields_and_flushes_eof_done() {
        let sse = concat!(
            "data:\n",
            "data:   \n",
            "data: {\"error\":null,\"choices\":[{\"delta\":{\"content\":null,\"tool_calls\":null}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":null,\"tool_calls\":[]}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":null},\"text\":\"Hi\"}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\" there\"}}]}\n",
            "data: [DONE]"
        );
        assert_eq!(feed(sse).unwrap(), "Hi there");
    }

    #[test]
    fn emits_non_empty_tool_calls_and_errors_on_non_null_error() {
        let with_tools = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"\",\"tool_calls\":[{\"id\":\"1\"}]}}]}\n",
            "data: {\"type\":\"message_stop\"}"
        );
        assert_eq!(feed(with_tools).unwrap(), "[{\"id\":\"1\"}]");

        let with_err = "data: {\"error\":{\"message\":\"boom\"}}\n";
        assert!(matches!(feed(with_err), Err(ApiError::Rejected(502, _))));
    }
}
