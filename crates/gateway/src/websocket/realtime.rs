use crate::error::Failure;
use serde_json::{Value, json};

/// A paid Realtime turn carries its complete text input. Audio/VAD and transcription can incur costs before response.create.
pub(super) fn manual(v: &mut Value, metered: bool) -> Result<(), Failure> {
    if !v.is_object() {
        return Err(Failure::invalid("expected a Realtime response object"));
    }
    if !metered {
        return Ok(());
    }
    let invalid =
        || Failure::invalid("metered Realtime requires manual text turns with inline input");
    let fields = v.as_object().ok_or_else(invalid)?;
    if fields.keys().any(|k| {
        !matches!(
            k.as_str(),
            "max_output_tokens"
                | "output_modalities"
                | "conversation"
                | "input"
                | "instructions"
                | "metadata"
        )
    }) || v
        .get("conversation")
        .is_some_and(|x| !x.is_null() && x != "none")
        || v.get("output_modalities")
            .is_some_and(|x| !x.is_null() && x != &json!(["text"]))
        || v.get("instructions")
            .is_some_and(|x| !x.is_null() && !x.is_string())
    {
        return Err(invalid());
    }
    let items = v["input"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(invalid)?;
    for item in items {
        if item.get("type").is_some_and(|x| x != "message")
            || !matches!(
                item["role"].as_str(),
                Some("user" | "developer" | "system" | "assistant")
            )
            || item.as_object().is_none_or(|o| {
                o.keys()
                    .any(|k| !matches!(k.as_str(), "role" | "type" | "content"))
            })
            || item["content"].as_array().is_none_or(|parts| {
                parts.is_empty()
                    || parts.iter().any(|p| {
                        !matches!(p["type"].as_str(), Some("input_text" | "output_text"))
                            || !p["text"].is_string()
                            || p.as_object().is_none_or(|o| o.len() != 2)
                    })
            })
        {
            return Err(invalid());
        }
    }
    v["conversation"] = json!("none");
    v["output_modalities"] = json!(["text"]);
    if !v["instructions"].is_string() {
        v["instructions"] = json!("")
    }
    Ok(())
}
pub(super) fn control(v: &Value, metered: bool, active: bool) -> Result<(), Failure> {
    let valid = match v["type"].as_str() {
        Some("response.cancel") => active,
        Some("session.update") if !metered => {
            let s = &v["session"];
            s.is_object()
                && s.get("model").is_none()
                && [
                    s.get("turn_detection"),
                    s.pointer("/audio/input/turn_detection"),
                ]
                .into_iter()
                .flatten()
                .all(|t| t.is_null() || t["create_response"] == false)
        }
        Some(
            "input_audio_buffer.append"
            | "input_audio_buffer.commit"
            | "input_audio_buffer.clear"
            | "conversation.item.create"
            | "conversation.item.delete"
            | "conversation.item.truncate"
            | "conversation.item.retrieve"
            | "output_audio_buffer.clear",
        ) => !metered,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(Failure::invalid(
            "unsupported event for a manual Realtime session",
        ))
    }
}
