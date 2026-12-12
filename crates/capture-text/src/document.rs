use crate::message::{Message, push, text};
use serde_json::Value;

pub(crate) fn document(value: &Value) -> Vec<Message> {
    let mut out = Vec::new();
    if let Some(instructions) = value.get("instructions").or_else(|| value.get("system")) {
        push(&mut out, "system", text(instructions));
    }
    if let Some(parts) = value.pointer("/systemInstruction/parts") {
        push(&mut out, "system", text(parts));
    }
    for key in ["messages", "contents", "input", "output"] {
        match value.get(key) {
            Some(Value::Array(items)) => {
                for item in items {
                    let role = item["role"].as_str().unwrap_or(if key == "output" {
                        "assistant"
                    } else {
                        "user"
                    });
                    item_text(&mut out, role, item);
                }
            }
            Some(Value::String(input)) if key == "input" => push(&mut out, "user", input.clone()),
            _ => {}
        }
    }
    if let Some(choices) = value["choices"].as_array() {
        for choice in choices {
            if let Some(msg) = choice.get("message") {
                item_text(&mut out, msg["role"].as_str().unwrap_or("assistant"), msg);
            } else {
                push(&mut out, "assistant", text(&choice["text"]));
            }
        }
    }
    if let Some(candidates) = value["candidates"].as_array() {
        for candidate in candidates {
            let role = candidate["content"]["role"].as_str().unwrap_or("assistant");
            push(&mut out, role, text(&candidate["content"]["parts"]));
        }
    }
    if let Some(role) = value["role"].as_str() {
        item_text(&mut out, role, value);
    }
    if let Some(prompt) = value.get("prompt") {
        push(&mut out, "user", text(prompt));
    }
    out
}

fn item_text(out: &mut Vec<Message>, role: &str, item: &Value) {
    match item["type"].as_str() {
        Some("function_call_output") => push(out, "tool", text(&item["output"])),
        Some("function_call") => push(out, "assistant", text(&item["arguments"])),
        _ => {
            for field in ["reasoning_content", "reasoning"] {
                push(out, role, text(&item[field]));
            }
            push(
                out,
                role,
                text(
                    item.get("content")
                        .or_else(|| item.get("parts"))
                        .unwrap_or(item),
                ),
            );
        }
    }
    if let Some(calls) = item["tool_calls"].as_array() {
        for call in calls {
            push(out, "assistant", text(&call["function"]["arguments"]));
        }
    }
}
