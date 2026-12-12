use crate::error::{Error, Result};
use serde_json::{Value, json};
use std::collections::HashMap;

// CLIProxyAPI replays a call without the signature Google issued for it under this marker
// (`antigravity_openai_request.go`, `antigravityFunctionThoughtSignature`).
const UNSIGNED_CALL: &str = "skip_thought_signature_validator";

fn text(v: &Value) -> Result<&str> {
    v.as_str().ok_or(Error::Invalid)
}

fn is_data_url(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
}

fn parse_data_url(url: &str) -> Option<(String, &str)> {
    let rest = url
        .get(..5)
        .filter(|p| p.eq_ignore_ascii_case("data:"))
        .map(|_| &url[5..])?;
    let (meta, data) = rest.split_once(',')?;
    let mut params = meta.split(';').map(str::trim);
    let mime = params.next()?;
    let has_base64 = params.any(|p| p.eq_ignore_ascii_case("base64"));
    if !has_base64 || mime.is_empty() || data.is_empty() {
        return None;
    }
    Some((mime.to_ascii_lowercase(), data))
}

fn audio_mime(format: &str) -> Result<String> {
    let lower = format.trim().to_ascii_lowercase();
    let mime = match lower.as_str() {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "aiff" => "audio/aiff",
        "webm" => "audio/webm",
        "m4a" | "mp4" => "audio/mp4",
        other if other.starts_with("audio/") => return Ok(other.to_owned()),
        _ => return Err(Error::Unsupported("unsupported audio format")),
    };
    Ok(mime.to_owned())
}

/// The Gemini parts of one message's content.
pub(crate) fn parts(content: &Value) -> Result<Vec<Value>> {
    if let Some(s) = content.as_str() {
        return Ok(vec![json!({"text":s})]);
    }
    content
        .as_array()
        .ok_or(Error::Invalid)?
        .iter()
        .map(|part| match text(&part["type"])? {
            "input_text" | "output_text" | "text" => Ok(json!({"text":text(&part["text"])?})),
            "input_image" => {
                let url = text(&part["image_url"])?;
                if !is_data_url(url) {
                    return Err(Error::Unsupported(
                        "this provider takes images as base64 data URLs",
                    ));
                }
                let (mime, data) = parse_data_url(url).ok_or(Error::Invalid)?;
                if !matches!(
                    mime.as_str(),
                    "image/jpeg" | "image/png" | "image/gif" | "image/webp"
                ) {
                    return Err(Error::Unsupported("unsupported image media type"));
                }
                Ok(json!({"inlineData":{"mimeType":mime,"data":data}}))
            }
            "input_file" => {
                if part.get("file_id").is_some_and(|v| !v.is_null())
                    || part.get("file_url").is_some_and(|v| !v.is_null())
                {
                    return Err(Error::Unsupported(
                        "this provider takes files as base64 data URLs",
                    ));
                }
                let raw = text(&part["file_data"])?;
                let (mime, data) = if is_data_url(raw) {
                    parse_data_url(raw).ok_or(Error::Invalid)?
                } else if !raw.is_empty()
                    && !raw.contains("://")
                    && part["filename"]
                        .as_str()
                        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".pdf"))
                {
                    ("application/pdf".to_owned(), raw)
                } else {
                    return Err(Error::Unsupported(
                        "this provider takes files as base64 data URLs",
                    ));
                };
                Ok(json!({"inlineData":{"mimeType":mime,"data":data}}))
            }
            "input_audio" => {
                let audio = &part["input_audio"];
                let data = text(&audio["data"])?;
                let format = text(&audio["format"])?;
                if data.is_empty() || data.contains("://") {
                    return Err(Error::Invalid);
                }
                let mime = audio_mime(format)?;
                Ok(json!({"inlineData":{"mimeType":mime,"data":data}}))
            }
            _ => Err(Error::Unsupported("unsupported content type")),
        })
        .collect()
}

/// Splits Responses input items into the system instruction's parts and Gemini `contents`.
/// Consecutive items of one role share a turn, as Gemini requires alternating roles.
pub(crate) fn turns(items: &[Value], system: &mut Vec<Value>) -> Result<Vec<Value>> {
    let mut contents: Vec<Value> = vec![];
    let mut calls: HashMap<&str, &str> = HashMap::new();
    for item in items {
        let (role, mut new) = match item["type"].as_str().unwrap_or("message") {
            "message" => {
                let new = parts(&item["content"])?;
                match text(&item["role"])? {
                    "system" | "developer" if contents.is_empty() => {
                        system.extend(new);
                        continue;
                    }
                    "system" | "developer" => {
                        return Err(Error::Unsupported(
                            "mid-conversation system instructions require a compatible provider",
                        ));
                    }
                    "user" => ("user", new),
                    "assistant" => ("model", new),
                    _ => return Err(Error::Invalid),
                }
            }
            "function_call" => {
                let raw = text(&item["arguments"])?;
                let args: Value = if raw.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(raw).map_err(|_| Error::Invalid)?
                };
                if !args.is_object() {
                    return Err(Error::Invalid);
                }
                let (id, name) = (text(&item["call_id"])?, text(&item["name"])?);
                calls.insert(id, name);
                let call = json!({"id":id,"name":name,"args":args});
                (
                    "model",
                    vec![json!({"functionCall":call,"thoughtSignature":UNSIGNED_CALL})],
                )
            }
            "function_call_output" => {
                let id = text(&item["call_id"])?;
                // Gemini names the function on its result; Responses only carries the call ID.
                let name = calls.get(id).ok_or(Error::Invalid)?;
                let mut turn_parts = Vec::new();
                let result_text = match &item["output"] {
                    Value::String(s) => s.clone(),
                    Value::Array(_) => {
                        let mut joined = String::new();
                        for part in parts(&item["output"])? {
                            if let Some(t) = part["text"].as_str() {
                                joined.push_str(t);
                            } else {
                                turn_parts.push(part);
                            }
                        }
                        joined
                    }
                    _ => return Err(Error::Invalid),
                };
                let mut out = vec![
                    json!({"functionResponse":{"id":id,"name":name,"response":{"result":result_text}}}),
                ];
                out.append(&mut turn_parts);
                ("user", out)
            }
            _ => return Err(Error::Unsupported("unsupported Responses input item")),
        };
        match contents.last_mut().filter(|c| c["role"] == role) {
            Some(prev) => prev["parts"]
                .as_array_mut()
                .ok_or(Error::Invalid)?
                .append(&mut new),
            None => contents.push(json!({"role":role,"parts":new})),
        }
    }
    if contents.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(contents)
}
