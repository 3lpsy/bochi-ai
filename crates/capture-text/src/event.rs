use crate::{
    document::document,
    message::{Message, push, text},
};
use serde_json::Value;

/// Decode one SSE data line or WebSocket event. Delta text keeps its original whitespace.
pub fn event_text(line: &str) -> Vec<Message> {
    parse_event(line).map(|e| fragments(&e)).unwrap_or_default()
}

fn parse_event(line: &str) -> Option<Value> {
    let line = line.trim();
    let data = line.strip_prefix("data:").unwrap_or(line).trim_start();
    data.starts_with('{')
        .then(|| serde_json::from_str(data).ok())
        .flatten()
}

fn fragments(value: &Value) -> Vec<Message> {
    let mut out = Vec::new();
    if let Some(choices) = value["choices"].as_array() {
        for c in choices {
            let delta = &c["delta"];
            for field in ["reasoning_content", "reasoning", "content", "refusal"] {
                push(&mut out, "assistant", text(&delta[field]));
            }
            if let Some(calls) = delta["tool_calls"].as_array() {
                for call in calls {
                    push(&mut out, "assistant", text(&call["function"]["arguments"]));
                }
            }
            push(&mut out, "assistant", text(&c["text"]));
        }
    }
    match value["type"].as_str() {
        Some(
            "response.output_text.delta"
            | "response.refusal.delta"
            | "response.function_call_arguments.delta"
            | "response.audio_transcript.delta"
            | "response.output_audio_transcript.delta",
        ) => push(&mut out, "assistant", text(&value["delta"])),
        Some("content_block_delta") => {
            for field in ["text", "partial_json", "thinking"] {
                push(&mut out, "assistant", text(&value["delta"][field]));
            }
        }
        Some("content_block_start") => {
            let block = &value["content_block"];
            if block["type"] == "tool_use"
                && block["input"]
                    .as_object()
                    .is_some_and(serde_json::Map::is_empty)
            {
                push(&mut out, "assistant", text(&block["name"]));
            } else {
                push(&mut out, "assistant", text(block));
            }
        }
        Some("response.create" | "response.completed" | "response.done") => {
            out.extend(document(&value["response"]))
        }
        Some("conversation.item.create") => out.extend(document(&value["item"])),
        _ => {}
    }
    if out.is_empty() {
        out = document(value);
    }
    out
}

/// Read a chat document, a Responses document, or an event stream. A completed response can repeat its deltas.
pub fn messages(input: &str) -> Vec<Message> {
    if let Ok(value) = serde_json::from_str::<Value>(input) {
        return fragments(&value);
    }
    let mut out: Vec<Message> = Vec::new();
    for value in input.lines().filter_map(parse_event) {
        let completed = matches!(
            value["type"].as_str(),
            Some("response.completed" | "response.done")
        );
        let fragments = fragments(&value);
        if completed && !fragments.is_empty() {
            out = fragments;
            continue;
        }
        for part in fragments {
            if let Some(last) = out.last_mut().filter(|last| last.role == part.role) {
                last.text.push_str(&part.text);
            } else {
                out.push(part);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shows_roles_and_skips_encoded_attachments() {
        let input = r#"{"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:example"}},{"type":"text","text":"Why?"}]},{"role":"assistant","content":"Here is why."}]}"#;
        assert_eq!(
            messages(input),
            vec![
                Message::new("user", "Why?".into()),
                Message::new("assistant", "Here is why.".into())
            ]
        );
    }

    #[test]
    fn joins_wire_fragments_without_inventing_spaces_or_repeating_the_final_response() {
        let input = "data: {\"choices\":[{\"delta\":{\"content\":\"paved \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"loop\"}}]}\n\ndata: [DONE]";
        assert_eq!(
            messages(input),
            vec![Message::new("assistant", "paved loop".into())]
        );
        let events = r#"{"type":"response.output_text.delta","delta":"paved "}
{"type":"response.completed","response":{"output":[{"role":"assistant","content":[{"type":"output_text","text":"paved loop"}]}]}}"#;
        assert_eq!(messages(events), messages(input));
    }

    #[test]
    fn extracts_reasoning_deltas_anthropic_blocks_and_gemini_function_parts() {
        let reasoning_stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"think \"}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"deep\"}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\" answer\"}}]}\n",
        );
        assert_eq!(
            messages(reasoning_stream),
            vec![Message::new("assistant", "think deep answer".into())]
        );

        let anthropic = r#"{"role":"assistant","content":[{"type":"thinking","thinking":"plan first"},{"type":"tool_use","name":"lookup","input":{"id":42}},{"type":"text","text":"done"}]}"#;
        assert_eq!(
            messages(anthropic),
            vec![Message::new(
                "assistant",
                "plan first\nlookup({\"id\":42})\ndone".into()
            )]
        );

        let gemini_req = r#"{"contents":[{"role":"model","parts":[{"functionCall":{"name":"weather","args":{"city":"NYC"}}}]},{"role":"function","parts":[{"functionResponse":{"name":"weather","response":{"temp":72}}}]}]}"#;
        assert_eq!(
            messages(gemini_req),
            vec![
                Message::new("assistant", "weather({\"city\":\"NYC\"})".into()),
                Message::new("tool", "weather({\"temp\":72})".into()),
            ]
        );
    }
}
