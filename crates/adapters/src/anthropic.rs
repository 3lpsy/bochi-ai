use crate::{
    conversion::{allow, copy, inputs, is_data_url, list, parse_data_url, text},
    error::{AdapterError, Result},
};
use serde_json::{Value, json};

fn is_empty_text(block: &Value) -> bool {
    block["type"] == "text" && block["text"].as_str().is_some_and(str::is_empty)
}

fn content(input: &Value) -> Result<Vec<Value>> {
    if let Some(s) = input.as_str() {
        return Ok(vec![json!({"type":"text","text":s})]);
    }
    list(input)?
        .iter()
        .map(|part| match text(&part["type"])? {
            "input_text" | "output_text" | "text" => {
                Ok(json!({"type":"text","text":text(&part["text"])?}))
            }
            "input_image" => {
                let url = text(&part["image_url"])?;
                let source = if is_data_url(url) {
                    let (mime, body) = parse_data_url(url).ok_or(AdapterError::Invalid)?;
                    if !matches!(
                        mime.as_str(),
                        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
                    ) {
                        return Err(AdapterError::Unsupported("unsupported image media type"));
                    }
                    json!({"type":"base64","media_type":mime,"data":body})
                } else if url.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://")) {
                    json!({"type":"url","url":url})
                } else {
                    return Err(AdapterError::Invalid);
                };
                Ok(json!({"type":"image","source":source}))
            }
            "input_file" => {
                allow(part, &["type", "file_data", "filename"])?;
                let raw = text(&part["file_data"])?;
                let (mime, data) = if is_data_url(raw) {
                    parse_data_url(raw).ok_or(AdapterError::Invalid)?
                } else if !raw.is_empty()
                    && !raw.contains("://")
                    && part["filename"]
                        .as_str()
                        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".pdf"))
                {
                    ("application/pdf".to_owned(), raw)
                } else {
                    return Err(AdapterError::Unsupported("unsupported file media type"));
                };
                if mime != "application/pdf" {
                    return Err(AdapterError::Unsupported("unsupported file media type"));
                }
                Ok(json!({"type":"document","source":{"type":"base64","media_type":mime,"data":data}}))
            }
            _ => Err(AdapterError::Unsupported(
                "unsupported Messages content type",
            )),
        })
        .collect()
}

pub(crate) fn to_messages(body: &Value, model: &str, stream: bool) -> Result<Value> {
    allow(
        body,
        &[
            "model",
            "input",
            "instructions",
            "stream",
            "max_output_tokens",
            "temperature",
            "top_p",
            "stop",
            "tool_choice",
            "tools",
            "parallel_tool_calls",
            "text",
            "store",
        ],
    )?;
    if body["store"] == true {
        return Err(AdapterError::Unsupported(
            "storing Responses on this provider is unsupported",
        ));
    }
    let mut messages: Vec<Value> = vec![];
    let mut system = vec![];
    if let Some(v) = body.get("instructions").filter(|v| !v.is_null()) {
        system.extend(content(v)?);
    }
    for item in inputs(&body["input"])? {
        let kind = item["type"].as_str().unwrap_or("message");
        let (role, mut blocks) = match kind {
            "message" => {
                let role = text(&item["role"])?;
                let blocks = content(&item["content"])?;
                if matches!(role, "system" | "developer") {
                    if !messages.is_empty() {
                        return Err(AdapterError::Unsupported(
                            "mid-conversation system instructions require a compatible provider",
                        ));
                    }
                    system.extend(blocks);
                    continue;
                }
                if !matches!(role, "user" | "assistant") {
                    return Err(AdapterError::Invalid);
                }
                (role, blocks)
            }
            "function_call" => {
                let raw = text(&item["arguments"])?;
                let args: Value = if raw.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(raw).map_err(|_| AdapterError::Invalid)?
                };
                if !args.is_object() {
                    return Err(AdapterError::Invalid);
                }
                (
                    "assistant",
                    vec![
                        json!({"type":"tool_use","id":text(&item["call_id"])?,"name":text(&item["name"])?,"input":args}),
                    ],
                )
            }
            "function_call_output" => {
                let output = match &item["output"] {
                    Value::String(s) => Value::String(s.clone()),
                    Value::Array(_) => Value::Array(content(&item["output"])?),
                    _ => return Err(AdapterError::Invalid),
                };
                (
                    "user",
                    vec![
                        json!({"type":"tool_result","tool_use_id":text(&item["call_id"])?,"content":output}),
                    ],
                )
            }
            _ => {
                return Err(AdapterError::Unsupported(
                    "unsupported Responses input item",
                ));
            }
        };
        if let Some(prev) = messages.last_mut().filter(|m| m["role"] == role) {
            prev["content"]
                .as_array_mut()
                .ok_or(AdapterError::Invalid)?
                .append(&mut blocks);
        } else {
            messages.push(json!({"role":role,"content":blocks}));
        }
    }
    if messages.is_empty() {
        return Err(AdapterError::Invalid);
    }
    for msg in &mut messages {
        if let Some(blocks) = msg["content"].as_array_mut()
            && blocks.iter().any(|b| !is_empty_text(b))
        {
            blocks.retain(|b| !is_empty_text(b));
        }
    }
    if system.iter().any(|b| !is_empty_text(b)) {
        system.retain(|b| !is_empty_text(b));
    }
    let mut out = json!({"model":model,"messages":messages,"max_tokens":4096,"stream":stream});
    if !system.is_empty() {
        out["system"] = Value::Array(system);
    }
    for (from, to) in [
        ("temperature", "temperature"),
        ("top_p", "top_p"),
        ("max_output_tokens", "max_tokens"),
    ] {
        copy(body, &mut out, from, to);
    }
    if let Some(stop) = body.get("stop").filter(|v| !v.is_null()) {
        out["stop_sequences"] = if stop.is_string() {
            json!([stop])
        } else {
            stop.clone()
        };
    }
    let mut has_tools = false;
    if let Some(tools) = body.get("tools").filter(|v| !v.is_null()) {
        let mut result = vec![];
        for f in list(tools)? {
            if f["type"] != "function" {
                return Err(AdapterError::Unsupported(
                    "hosted tools require a provider supporting this tool type",
                ));
            }
            allow(f, &["type", "name", "description", "parameters", "strict"])?;
            let schema = f
                .get("parameters")
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| json!({"type":"object","properties":{}}));
            let mut spec = json!({"name":text(&f["name"])?,"input_schema":schema});
            for field in ["description", "strict"] {
                copy(f, &mut spec, field, field);
            }
            result.push(spec);
        }
        if !result.is_empty() {
            has_tools = true;
            out["tools"] = Value::Array(result);
        }
    }
    let choice = body.get("tool_choice").filter(|v| !v.is_null());
    let parallel = body
        .get("parallel_tool_calls")
        .filter(|v| !v.is_null())
        .and_then(Value::as_bool);
    if choice.is_some() || (has_tools && parallel.is_some()) {
        let mut c = match choice {
            None => json!({"type":"auto"}),
            Some(v) if *v == "auto" => json!({"type":"auto"}),
            Some(v) if *v == "required" => json!({"type":"any"}),
            Some(v) if *v == "none" => json!({"type":"none"}),
            Some(v) if v["type"] == "function" => json!({"type":"tool","name":text(&v["name"])?}),
            _ => return Err(AdapterError::Unsupported("unsupported tool choice")),
        };
        if let Some(parallel) = parallel
            && c["type"] != "none"
        {
            c["disable_parallel_tool_use"] = json!(!parallel);
        }
        if has_tools || c["type"] != "auto" {
            out["tool_choice"] = c;
        }
    }
    if let Some(fmt) = body.pointer("/text/format") {
        match text(&fmt["type"])? {
            "text" => {}
            "json_schema" => {
                if !fmt["schema"].is_object() {
                    return Err(AdapterError::Invalid);
                }
                out["output_config"] =
                    json!({"format":{"type":"json_schema","schema":fmt["schema"]}});
            }
            _ => {
                return Err(AdapterError::Unsupported(
                    "this provider requires an explicit JSON schema",
                ));
            }
        }
    }
    Ok(out)
}
