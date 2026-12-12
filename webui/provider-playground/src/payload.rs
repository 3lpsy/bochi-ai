use super::message::Message;
use super::params::Checked;
use serde_json::{Value, json};

/// A Chat Completions body: the system prompt, the answered history, then `next` if any.
/// Failed replies and the user turns they answered stay out, so a retry does not repeat them.
pub fn chat_body(
    model: &str,
    system: &str,
    history: &[Message],
    next: Option<&str>,
    params: Checked,
    stream: bool,
) -> Value {
    let mut messages = Vec::new();
    if !system.trim().is_empty() {
        messages.push(json!({"role":"system","content":system}));
    }
    let answered = history
        .iter()
        .enumerate()
        .filter(|(i, m)| !m.failed && !history.get(i + 1).is_some_and(|n| n.failed))
        .map(|(_, m)| json!({"role":m.role.wire(),"content":m.content}));
    messages.extend(answered);
    if let Some(text) = next.filter(|t| !t.trim().is_empty()) {
        messages.push(json!({"role":"user","content":text}));
    }
    let mut body = json!({"model":model,"messages":messages,"stream":stream});
    if let Some(t) = params.temperature {
        body["temperature"] = json!(t);
    }
    if let Some(n) = params.max_tokens {
        body["max_tokens"] = json!(n);
    }
    body
}

#[cfg(test)]
mod tests {
    use super::chat_body;
    use crate::message::Message;
    use crate::params::Checked;
    use serde_json::json;

    #[test]
    fn the_body_carries_system_history_and_parameters() {
        let mut failed = Message::reply("m".into());
        failed.failed = true;
        let mut answer = Message::reply("m".into());
        answer.content = "Hello".into();
        let history = [
            Message::user("Hi".into()),
            answer,
            Message::user("Lost".into()),
            failed,
        ];
        let params = Checked {
            temperature: Some(0.2),
            max_tokens: Some(64),
        };
        let body = chat_body("m", "Be brief.", &history, Some("Again"), params, true);
        assert_eq!(
            body["messages"],
            json!([
                {"role":"system","content":"Be brief."},
                {"role":"user","content":"Hi"},
                {"role":"assistant","content":"Hello"},
                {"role":"user","content":"Again"}
            ])
        );
        assert_eq!(
            (body["temperature"].clone(), body["max_tokens"].clone()),
            (json!(0.2), json!(64))
        );
        assert_eq!(body["stream"], true);
        let bare = chat_body("m", " ", &[], None, Checked::default(), false);
        assert_eq!(bare["messages"], json!([]));
        assert!(bare.get("temperature").is_none());
    }
}
