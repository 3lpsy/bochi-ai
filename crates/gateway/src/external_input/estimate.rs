use serde_json::{Map, Value};

/// Prompt tokens a provider may add for its tool-use preamble when a request declares tools.
const TOOL_PREAMBLE_TOKENS: u64 = 1024;
/// Conservative per-image vision token floor and media payload cap so base64 bytes do not count 1:1.
pub(crate) const INLINE_IMAGE_TOKENS: u64 = 2048;

/// The allowance added to the size bound for client tools and inline vision images.
pub(crate) fn tool_allowance(value: &Value) -> u64 {
    let tools = match value.get("tools") {
        Some(Value::Array(tools)) if !tools.is_empty() => TOOL_PREAMBLE_TOKENS,
        _ => 0,
    };
    let images = count_inline_images(value, true).saturating_mul(INLINE_IMAGE_TOKENS);
    tools.saturating_add(images)
}

/// Estimates JSON input size while capping inline base64 media payloads so multi-MiB
/// attachments do not count 1:1 as prompt tokens.
pub(crate) fn estimated_input_tokens(value: &Value) -> u64 {
    match value {
        Value::Null => 4,
        Value::Bool(true) => 4,
        Value::Bool(false) => 5,
        Value::Number(n) => n.to_string().len() as u64,
        Value::String(s) => (s.len() as u64).saturating_add(2),
        Value::Array(items) => {
            let inner = items
                .iter()
                .map(estimated_input_tokens)
                .fold(0u64, u64::saturating_add);
            inner
                .saturating_add(items.len().saturating_sub(1) as u64)
                .saturating_add(2)
        }
        Value::Object(fields) => {
            let is_typed_media = ["media_type", "mimeType", "mime_type"]
                .iter()
                .any(|k| fields.get(*k).is_some_and(Value::is_string));
            let is_image_obj = is_inline_image(fields);
            let is_audio_obj = fields.get("format").is_some_and(Value::is_string)
                && fields.get("data").is_some_and(Value::is_string);
            let inner = fields
                .iter()
                .map(|(k, v)| {
                    let key_len = (k.len() as u64).saturating_add(3);
                    let val_len = match (k.as_str(), v) {
                        // Inline images receive `INLINE_IMAGE_TOKENS` via `tool_allowance`.
                        ("url" | "image_url", Value::String(s)) if is_data_url(s) => {
                            if is_image_data_url(s) {
                                0
                            } else {
                                (s.len() as u64).min(INLINE_IMAGE_TOKENS)
                            }
                        }
                        ("file_data", Value::String(s)) => {
                            (s.len() as u64).min(INLINE_IMAGE_TOKENS)
                        }
                        ("data", Value::String(s)) if is_typed_media => {
                            if is_image_obj {
                                0
                            } else {
                                (s.len() as u64).min(INLINE_IMAGE_TOKENS)
                            }
                        }
                        ("data", Value::String(s)) if is_audio_obj => {
                            (s.len() as u64).min(INLINE_IMAGE_TOKENS)
                        }
                        _ => estimated_input_tokens(v),
                    };
                    key_len.saturating_add(val_len)
                })
                .fold(0u64, u64::saturating_add);
            inner
                .saturating_add(fields.len().saturating_sub(1) as u64)
                .saturating_add(2)
        }
    }
}

fn count_inline_images(value: &Value, is_root: bool) -> u64 {
    match value {
        Value::Object(fields) => {
            let own = u64::from(is_inline_image(fields));
            let kind = fields.get("type").and_then(Value::as_str);
            let nested = fields.iter().fold(0u64, |acc, (name, child)| {
                let skip = matches!(
                    name.as_str(),
                    "tools" | "functions" | "generationConfig" | "generation_config"
                ) || (matches!(name.as_str(), "json_schema" | "schema")
                    && kind == Some("json_schema"))
                    || (name == "input"
                        && !is_root
                        && kind == Some("tool_use")
                        && child.is_object())
                    || (matches!(name.as_str(), "functionCall" | "function_call")
                        && child.is_object())
                    || (matches!(name.as_str(), "functionResponse" | "function_response")
                        && child.is_object());
                if skip {
                    acc
                } else {
                    acc.saturating_add(count_inline_images(child, false))
                }
            });
            own.saturating_add(nested)
        }
        Value::Array(items) => items.iter().fold(0u64, |acc, item| {
            acc.saturating_add(count_inline_images(item, false))
        }),
        _ => 0,
    }
}

fn is_data_url(s: &str) -> bool {
    s.as_bytes()
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"data:"))
}

fn is_image_data_url(s: &str) -> bool {
    s.as_bytes()
        .get(..11)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"data:image/"))
}

fn is_inline_image(fields: &Map<String, Value>) -> bool {
    let text = |name: &str| fields.get(name).and_then(Value::as_str);
    ["url", "image_url"]
        .iter()
        .any(|name| text(name).is_some_and(is_image_data_url))
        || ["media_type", "mimeType", "mime_type"].iter().any(|name| {
            text(name).is_some_and(|v| {
                v.as_bytes()
                    .get(..6)
                    .is_some_and(|p| p.eq_ignore_ascii_case(b"image/"))
            })
        })
}
