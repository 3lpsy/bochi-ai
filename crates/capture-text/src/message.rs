use serde_json::Value;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub role: String,
    pub text: String,
}

impl Message {
    pub(crate) fn new(role: &str, text: String) -> Self {
        let role = match role {
            "model" => "assistant",
            "function" => "tool",
            name => name,
        };
        Self {
            role: role.to_owned(),
            text,
        }
    }
}

pub(crate) fn push(out: &mut Vec<Message>, role: &str, text: String) {
    if !text.is_empty() {
        out.push(Message::new(role, text));
    }
}

fn format_tool_call(name: Option<&str>, payload: Option<&Value>) -> String {
    let name = name.filter(|s| !s.is_empty());
    let json = payload
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::to_string(v).ok());
    match (name, json) {
        (Some(name), Some(args)) => format!("{name}({args})"),
        (Some(name), None) => name.to_owned(),
        (None, Some(args)) => args,
        (None, None) => String::new(),
    }
}

// Image, audio and attachment objects can contain encoded bytes. Leave those in the raw view.
pub(crate) fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(_) => value
            .get("text")
            .and_then(Value::as_str)
            .or_else(|| value.get("refusal").and_then(Value::as_str))
            .or_else(|| value.get("transcript").and_then(Value::as_str))
            .or_else(|| value.get("thinking").and_then(Value::as_str))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if value["type"] == "tool_result" {
                    text(&value["content"])
                } else if value["type"] == "tool_use" {
                    format_tool_call(value["name"].as_str(), value.get("input"))
                } else if let Some(call) = value.get("functionCall").filter(|v| v.is_object()) {
                    format_tool_call(call["name"].as_str(), call.get("args"))
                } else if let Some(resp) = value.get("functionResponse").filter(|v| v.is_object()) {
                    format_tool_call(resp["name"].as_str(), resp.get("response"))
                } else {
                    String::new()
                }
            }),
        _ => String::new(),
    }
}
