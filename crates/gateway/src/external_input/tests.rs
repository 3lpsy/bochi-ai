use super::INLINE_IMAGE_TOKENS;
use crate::body::Payload;
use serde_json::{Value, json};

const CHAT: &str = "/v1/chat/completions";
const LIMIT: u32 = 200_000;

fn bound(request: Value) -> u64 {
    Payload::json(request).input_bound(CHAT, LIMIT)
}

fn chat(extra: Value) -> Value {
    let mut request = json!({"model":"m","messages":[{"role":"user","content":"hi"}]});
    request
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    request
}

#[test]
fn client_tools_and_inline_media_are_bounded_by_the_body() {
    let plain = bound(chat(json!({})));
    assert!(plain < 200);
    for tools in [
        json!([{"type":"function","function":{"name":"lookup","parameters":{"type":"object",
            "properties":{"url":{"type":"string","default":"https://example.com"},
            "file":{"type":"file"}}}}}]),
        json!([{"name":"lookup","description":"find","input_schema":{"type":"object",
            "properties":{"url":{"type":"string","examples":["https://example.com"]}}}}]),
        json!([{"functionDeclarations":[{"name":"lookup","parameters":{"type":"object",
            "properties":{"uri":{"type":"string","default":"https://example.com"}}}}]}]),
    ] {
        let with_tools = bound(chat(json!({"tools":tools})));
        assert!(
            with_tools > plain + 1024 && with_tools < 2_500,
            "{with_tools}"
        );
    }
    // Client tool-call arguments and structured output schemas with URLs stay body-bounded.
    for request in [
        json!({"model":"m","messages":[{"role":"assistant","content":[
            {"type":"tool_use","id":"t1","name":"fetch","input":{"url":"https://example.com","type":"document"}}
        ]}]}),
        json!({"model":"m","contents":[{"parts":[
            {"functionCall":{"name":"fetch","args":{"url":"https://example.com"}}},
            {"functionResponse":{"name":"fetch","response":{"file_url":"https://example.com"}}}
        ]}]}),
        json!({"model":"m","response_format":{"type":"json_schema","json_schema":{
            "name":"out","schema":{"type":"object","properties":{"url":{"type":"string","default":"https://example.com"}}}
        }}}),
    ] {
        assert!(bound(request.clone()) < 1_000, "{request}");
    }
    // Inline audio stays tightly body-bounded; tiny inline images add the vision token floor.
    let audio = json!([{"role":"user","content":[
        {"type":"input_audio","input_audio":{"data":"AAAA","format":"wav"}}]}]);
    assert!(bound(json!({"model":"m","messages":audio})) < 300);

    let images = json!([{"role":"user","content":[
        {"type":"image_url","image_url":{"url":"data:image/png;base64,AAAA"}},
        {"inlineData":{"mimeType":"image/png","data":"AAAA"}}]}]);
    let image_bound = bound(json!({"model":"m","messages":images}));
    assert!(
        (2 * INLINE_IMAGE_TOKENS..10_000).contains(&image_bound),
        "{image_bound}"
    );
}

#[test]
fn remote_media_documents_and_hosted_tools_take_the_model_limit() {
    for request in [
        chat(json!({"tools":[{"type":"web_search_preview"}]})),
        chat(json!({"tools":[{"type":"web_search_20250305","name":"web_search"}]})),
        chat(json!({"tools":[{"googleSearch":{}}]})),
        chat(json!({"tools":[{"type":"function","function":{"name":"f"}},{"type":"mcp"}]})),
        json!({"messages":[{"role":"user","content":[
            {"type":"image_url","image_url":{"url":"https://images.example/cat.png"}}]}]}),
        json!({"messages":[{"role":"user","content":[
            {"type":"image","source":{"type":"url","url":"HTTPS://images.example/cat.png"}}]}]}),
        json!({"messages":[{"role":"user","content":[{"type":"document",
            "source":{"type":"base64","media_type":"application/pdf","data":"AAAA"}}]}]}),
        json!({"contents":[{"parts":[{"inlineData":{"mimeType":"application/pdf","data":"AAAA"}}]}]}),
    ] {
        assert_eq!(bound(request.clone()), u64::from(LIMIT), "{request}");
    }
}

#[test]
fn large_inline_base64_media_does_not_count_raw_bytes_as_tokens() {
    let huge = "A".repeat(2 * 1024 * 1024);
    for request in [
        json!({"model":"m","messages":[{"role":"user","content":[
            {"type":"image_url","image_url":{"url":format!("data:image/png;base64,{huge}")}}
        ]}]}),
        json!({"model":"m","input":[{"role":"user","content":[
            {"type":"input_image","image_url":format!("data:image/png;base64,{huge}")}
        ]}]}),
        json!({"model":"m","messages":[{"role":"user","content":[
            {"type":"image","source":{"type":"base64","media_type":"image/png","data":huge}}
        ]}]}),
        json!({"contents":[{"parts":[{"inlineData":{"mimeType":"image/png","data":huge}}]}]}),
        json!({"model":"m","messages":[{"role":"user","content":[
            {"type":"input_audio","input_audio":{"data":huge,"format":"wav"}}
        ]}]}),
    ] {
        let estimated = bound(request);
        assert!(
            (INLINE_IMAGE_TOKENS..10_000).contains(&estimated),
            "expected bounded media estimate, got {estimated}"
        );
    }
}
