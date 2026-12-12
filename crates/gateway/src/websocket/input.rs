use crate::Failure;
use serde_json::Value;

pub(super) fn is_inline_request(request: &Value) -> bool {
    if crate::remote_resources::is_remote_state_required(request)
        || request["background"] == true
        || request.get("prompt").is_some_and(|p| !p.is_null())
    {
        return false;
    }
    if let Some(tools) = request.get("tools").and_then(Value::as_array)
        && tools
            .iter()
            .any(|t| !matches!(t["type"].as_str(), Some("function" | "custom")))
    {
        return false;
    }
    fn is_data_url(value: Option<&Value>) -> bool {
        value.and_then(Value::as_str).is_some_and(|s| {
            let trimmed = s.trim();
            trimmed
                .as_bytes()
                .get(..5)
                .is_some_and(|p| p.eq_ignore_ascii_case(b"data:"))
                && trimmed.contains(',')
        })
    }
    fn has_field(fields: &serde_json::Map<String, Value>, name: &str) -> bool {
        fields.get(name).is_some_and(|v| !v.is_null())
    }
    fn is_inline(value: &Value) -> bool {
        match value {
            Value::Object(fields) => match fields.get("type").and_then(Value::as_str) {
                Some("item_reference") => false,
                Some("input_image") => {
                    !has_field(fields, "file_id")
                        && !has_field(fields, "file_url")
                        && is_data_url(fields.get("image_url"))
                }
                Some("input_file") => {
                    !has_field(fields, "file_id")
                        && !has_field(fields, "file_url")
                        && fields
                            .get("file_data")
                            .is_some_and(crate::remote_resources::is_inline_file_data)
                }
                Some("input_audio") => {
                    let inline_data = fields
                        .get("input_audio")
                        .and_then(|a| a.get("data"))
                        .or_else(|| fields.get("data"));
                    !has_field(fields, "file_id")
                        && !has_field(fields, "file_url")
                        && !has_field(fields, "audio_url")
                        && inline_data.is_some_and(crate::remote_resources::is_inline_file_data)
                }
                _ => fields.values().all(is_inline),
            },
            Value::Array(a) => a.iter().all(is_inline),
            _ => true,
        }
    }
    is_inline(&request["input"])
}

pub(super) fn codex_frame(v: &mut Value, model: &str) -> Result<(), Failure> {
    let mut source = std::mem::take(v);
    let obj = source
        .as_object_mut()
        .ok_or(Failure::invalid("invalid Codex frame"))?;
    let passthrough = ["type", "event_id", "generate", "previous_response_id"]
        .into_iter()
        .filter_map(|k| obj.remove(k).map(|field| (k, field)))
        .collect::<Vec<_>>();
    let prepared = bochi_ai_adapters::prepare("codex", "/v1/responses", source, model, None)
        .map_err(|_| Failure::invalid("unsupported Codex input"))?;
    *v = prepared.body;
    if let Some(body) = v.as_object_mut() {
        body.remove("stream");
    }
    for (key, value) in passthrough {
        v[key] = value;
    }
    Ok(())
}
