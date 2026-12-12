use crate::{
    conversion::{allow, copy, list, normalize_format, text},
    error::{AdapterError, Result},
};
use serde_json::{Value, json};

fn input_file(src: &Value, allowed: &[&str]) -> Result<Value> {
    allow(src, allowed)?;
    let data = text(&src["file_data"])?;
    if data.is_empty() || data.contains("://") {
        return Err(AdapterError::Unsupported(
            "inline file_data is required on this provider",
        ));
    }
    let mut out = json!({"type":"input_file","file_data":data});
    if let Some(name) = src.get("filename").filter(|v| !v.is_null()) {
        out["filename"] = json!(text(name)?);
    }
    Ok(out)
}

fn user_part(p: &Value) -> Result<Value> {
    match text(&p["type"])? {
        "text" | "input_text" => Ok(json!({"type":"input_text","text":text(&p["text"])?})),
        "image_url" => {
            let image = &p["image_url"];
            let mut out = if let Some(url) = image.as_str() {
                json!({"type":"input_image","image_url":url})
            } else {
                let mut o = json!({"type":"input_image","image_url":text(&image["url"])?});
                copy(image, &mut o, "detail", "detail");
                o
            };
            copy(p, &mut out, "detail", "detail");
            Ok(out)
        }
        "file" => {
            allow(p, &["type", "file"])?;
            input_file(&p["file"], &["file_data", "filename"])
        }
        "input_file" => input_file(p, &["type", "file_data", "filename"]),
        "input_audio" => {
            allow(p, &["type", "input_audio"])?;
            let audio = &p["input_audio"];
            allow(audio, &["data", "format"])?;
            let (data, format) = (text(&audio["data"])?, text(&audio["format"])?);
            if data.is_empty() || format.is_empty() || data.contains("://") {
                return Err(AdapterError::Invalid);
            }
            Ok(json!({"type":"input_audio","input_audio":{"data":data,"format":format}}))
        }
        _ => Err(AdapterError::Unsupported("unsupported chat content type")),
    }
}

fn parts(v: &Value, assistant: bool) -> Result<Value> {
    if v.is_string() {
        return Ok(v.clone());
    }
    let mut parts = vec![];
    for p in list(v)? {
        if assistant {
            parts.push(match text(&p["type"])? {
                "text" => json!({"type":"output_text","text":text(&p["text"])?}),
                "refusal" => json!({"type":"refusal","refusal":text(&p["refusal"])?}),
                _ => return Err(AdapterError::Unsupported("unsupported chat content type")),
            });
        } else {
            parts.push(user_part(p)?);
        }
    }
    Ok(Value::Array(parts))
}

fn tool_output(v: &Value) -> Result<Value> {
    if let Some(s) = v.as_str() {
        return Ok(Value::String(s.to_owned()));
    }
    let translated = list(v)?.iter().map(user_part).collect::<Result<Vec<_>>>()?;
    if translated.iter().all(|p| p["type"] == "input_text") {
        let joined: String = translated
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect();
        return Ok(Value::String(joined));
    }
    Ok(Value::Array(translated))
}

fn is_empty_content(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(items) => items
            .iter()
            .all(|p| p["type"] == "text" && p["text"].as_str().is_some_and(str::is_empty)),
        _ => false,
    }
}

fn assistant_content(content: &Value, refusal: Option<&str>) -> Result<Value> {
    let Some(refusal) = refusal.filter(|r| !r.is_empty()) else {
        return parts(content, true);
    };
    let mut items = match content {
        Value::Null => vec![],
        Value::String(s) if s.is_empty() => vec![],
        Value::String(s) => vec![json!({"type":"output_text","text":s})],
        Value::Array(_) => match parts(content, true)? {
            Value::Array(list) => list,
            _ => return Err(AdapterError::Invalid),
        },
        _ => return Err(AdapterError::Invalid),
    };
    items.push(json!({"type":"refusal","refusal":refusal}));
    Ok(Value::Array(items))
}

pub(crate) fn to_responses(body: &Value) -> Result<Value> {
    allow(
        body,
        &[
            "model",
            "messages",
            "stream",
            "stream_options",
            "tools",
            "tool_choice",
            "parallel_tool_calls",
            "response_format",
            "reasoning_effort",
            "temperature",
            "top_p",
            "max_tokens",
            "max_completion_tokens",
            "n",
            "stop",
            "store",
            "prompt_cache_key",
        ],
    )?;
    if body
        .get("n")
        .filter(|v| !v.is_null())
        .is_some_and(|v| v != 1)
    {
        return Err(AdapterError::Unsupported(
            "only one completion is supported",
        ));
    }
    if let Some(v) = body.get("stream_options").filter(|v| !v.is_null()) {
        allow(v, &["include_usage"])?;
    }
    let mut input = vec![];
    for message in list(&body["messages"])? {
        allow(
            message,
            &[
                "role",
                "content",
                "tool_calls",
                "tool_call_id",
                "name",
                "refusal",
            ],
        )?;
        if let Some(name) = message.get("name").filter(|v| !v.is_null()) {
            text(name)?;
        }
        let role = text(&message["role"])?;
        if role == "tool" {
            input.push(json!({"type":"function_call_output","call_id":text(&message["tool_call_id"])?,"output":tool_output(&message["content"])?}));
            continue;
        }
        if !matches!(role, "user" | "system" | "assistant" | "developer") {
            return Err(AdapterError::Invalid);
        }
        let refusal = match message.get("refusal").filter(|v| !v.is_null()) {
            Some(v) if role == "assistant" => Some(text(v)?),
            Some(_) => return Err(AdapterError::Invalid),
            None => None,
        };
        let calls = message.get("tool_calls").filter(|v| !v.is_null());
        let has_calls = calls.is_some_and(|v| !v.as_array().is_some_and(Vec::is_empty));
        let skip_empty = role == "assistant"
            && has_calls
            && refusal.is_none_or(str::is_empty)
            && is_empty_content(&message["content"]);
        if !skip_empty && (!message["content"].is_null() || refusal.is_some_and(|r| !r.is_empty()))
        {
            let content = if role == "assistant" {
                assistant_content(&message["content"], refusal)?
            } else {
                parts(&message["content"], false)?
            };
            input.push(json!({"type":"message","role":role,"content":content}));
        }
        if let Some(calls) = calls {
            if role != "assistant" {
                return Err(AdapterError::Invalid);
            }
            for call in list(calls)? {
                if call["type"] != "function" {
                    return Err(AdapterError::Unsupported("unsupported tool call"));
                }
                input.push(json!({"type":"function_call","call_id":text(&call["id"])?,"name":text(&call["function"]["name"])?,
                    "arguments":text(&call["function"]["arguments"])?}));
            }
        }
    }
    if input.is_empty() {
        return Err(AdapterError::Invalid);
    }
    let mut result = json!({"input":input});
    for k in [
        "temperature",
        "top_p",
        "parallel_tool_calls",
        "stream",
        "stop",
        "store",
        "prompt_cache_key",
    ] {
        copy(body, &mut result, k, k);
    }
    let has_max_tokens = body.get("max_tokens").is_some_and(|v| !v.is_null());
    let has_max_completion = body
        .get("max_completion_tokens")
        .is_some_and(|v| !v.is_null());
    if has_max_completion && has_max_tokens {
        return Err(AdapterError::Invalid);
    }
    for k in ["max_tokens", "max_completion_tokens"] {
        copy(body, &mut result, k, "max_output_tokens");
    }
    if let Some(v) = body.get("reasoning_effort").filter(|v| !v.is_null()) {
        result["reasoning"] = json!({"effort":v});
    }
    if let Some(v) = body.get("tools").filter(|v| !v.is_null()) {
        let mut tools = vec![];
        for tool in list(v)? {
            if tool["type"] != "function" {
                return Err(AdapterError::Unsupported("unsupported chat tool type"));
            }
            let mut function = tool["function"].clone();
            allow(&function, &["name", "description", "parameters", "strict"])?;
            if !function["name"].is_string() {
                return Err(AdapterError::Invalid);
            }
            function["type"] = json!("function");
            tools.push(function);
        }
        result["tools"] = Value::Array(tools);
    }
    if let Some(choice) = body.get("tool_choice").filter(|v| !v.is_null()) {
        result["tool_choice"] = if choice.is_string() {
            choice.clone()
        } else if choice["type"] == "function" {
            json!({"type":"function","name":text(&choice["function"]["name"])?})
        } else {
            return Err(AdapterError::Unsupported("unsupported tool choice"));
        };
    }
    if let Some(v) = body.get("response_format").filter(|v| !v.is_null()) {
        result["text"] = json!({"format":normalize_format(v)?});
    }
    Ok(result)
}
