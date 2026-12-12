use super::{is_remote_resource_query, is_remote_state_required};
use serde_json::json;

#[test]
fn shared_inference_distinguishes_inline_media_from_provider_objects() {
    for reference in [
        json!({"cachedContent":"cachedContents/example"}),
        json!({"contents":[{"parts":[{"file_data":{"file_uri":"files/example"}}]}]}),
        json!({"messages":[{"role":"assistant","audio":{"id":"example"}}]}),
        json!({"voice":{"id":"example"}}),
        json!({"input":[{"id":"example"}]}),
        json!({"input":[{"id":"example","type":null}]}),
    ] {
        assert!(is_remote_state_required(&reference));
    }
    assert!(!is_remote_state_required(
        &json!({"voice":"alloy","audio":{"format":"wav"}})
    ));
    assert!(!is_remote_state_required(
        &json!({"parts":[{"inlineData":{"mimeType":"text/plain","data":"YQ=="}}]})
    ));
    assert!(is_remote_resource_query(
        "cachedContent=cachedContents%2Fexample"
    ));
    assert!(!is_remote_resource_query("alt=sse"));
}

#[test]
fn client_tool_schemas_structured_outputs_and_arguments_are_allowed_on_shared_models() {
    let colliding_schema = json!({
        "type": "object",
        "properties": {
            "prompt": {"type": "string"},
            "container": {"type": "string"},
            "file_id": {"type": "string"},
            "conversation": {"type": "string"},
            "kind": {"type": "string", "const": "mcp"}
        }
    });
    for request in [
        // OpenAI Chat Completions function tools
        json!({"tools": [{"type": "function", "function": {"name": "task", "parameters": colliding_schema}}]}),
        // OpenAI Responses function and custom tools
        json!({"tools": [{"type": "function", "name": "task", "parameters": colliding_schema}]}),
        json!({"tools": [{"type": "custom", "name": "code", "format": {"type": "grammar", "prompt": {"syntax": "lark"}}}]}),
        // Legacy OpenAI functions
        json!({"functions": [{"name": "task", "parameters": colliding_schema}]}),
        // Anthropic client tools and tool_use arguments
        json!({"tools": [{"name": "task", "input_schema": colliding_schema}]}),
        json!({"tools": [{"type": "custom", "name": "task", "input_schema": colliding_schema}]}),
        json!({"messages": [{"role": "assistant", "content": [
            {"type": "tool_use", "id": "toolu_1", "name": "pods_log", "input": {"container": "nginx", "prompt": {"nested": true}}}
        ]}]}),
        // Gemini function declarations, generationConfig schema, and function calls/responses
        json!({"tools": [{"functionDeclarations": [{"name": "task", "parameters": colliding_schema, "response": colliding_schema}]}]}),
        json!({"generationConfig": {"responseSchema": colliding_schema}}),
        json!({"contents": [{"parts": [
            {"functionCall": {"name": "pods_log", "args": {"container": "nginx", "prompt": {"nested": true}}}},
            {"functionResponse": {"name": "pods_log", "response": {"container": "nginx", "file_id": "local"}}}
        ]}]}),
        // Structured output JSON schemas (Chat Completions and Responses)
        json!({"response_format": {"type": "json_schema", "json_schema": {"name": "out", "schema": colliding_schema}}}),
        json!({"text": {"format": {"type": "json_schema", "name": "out", "schema": colliding_schema}}}),
    ] {
        assert!(
            !is_remote_state_required(&request),
            "should allow {request}"
        );
    }
}

#[test]
fn hosted_tools_stored_prompts_and_smuggled_tool_references_remain_blocked() {
    for request in [
        json!({"prompt": {"id": "pmpt_123"}}),
        json!({"tools": [{"type": "file_search", "vector_store_ids": ["vs_1"]}]}),
        json!({"tools": [{"type": "code_interpreter", "container": {"type": "auto"}}]}),
        json!({"tools": [{"type": "mcp", "server_label": "remote"}]}),
        json!({"tools": [{"fileSearch": {"fileSearchStoreNames": ["fileSearchStores/1"]}}]}),
        json!({"tools": [{"type": "function", "function": {"name": "task", "parameters": {}}, "container": "cntr_1"}]}),
        json!({"tools": [{"type": "function", "function": {"name": "task", "file_id": "file_1", "parameters": {}}}]}),
        json!({"response_format": {"type": "json_schema", "json_schema": {}, "file_id": "file_1"}}),
        // Top-level type="tool_use" must not bypass Responses input inspection.
        json!({"model": "m", "type": "tool_use", "input": [{"type": "item_reference", "id": "item_1"}]}),
        json!({"model": "m", "type": "tool_use", "input": {"file_id": "file_1"}}),
        json!({"messages": [{"role": "assistant", "content": [
            {"type": "tool_use", "input": [{"type": "item_reference", "id": "item_1"}]}
        ]}]}),
    ] {
        assert!(is_remote_state_required(&request), "should block {request}");
    }
}

#[test]
fn inline_file_data_is_allowed_while_remote_file_references_remain_blocked() {
    for allowed in [
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "filename": "doc.pdf", "file_data": "data:application/pdf;base64,JVBERi0x"}
        ]}]}),
        json!({"messages": [{"role": "user", "content": [
            {"type": "file", "file": {"filename": "doc.pdf", "file_data": "JVBERi0x"}}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "fileData": "DATA:APPLICATION/PDF;charset=utf-8;base64,JVBERi0x"}
        ]}]}),
    ] {
        assert!(
            !is_remote_state_required(&allowed),
            "should allow {allowed}"
        );
    }
    for blocked in [
        json!({"input": [{"role": "user", "content": [{"type": "input_file", "file_id": "file-123"}]}]}),
        json!({"input": [{"role": "user", "content": [{"type": "input_file", "fileId": "file-123"}]}]}),
        json!({"input": [{"role": "user", "content": [{"type": "input_file", "file_url": "https://example.com/a.pdf"}]}]}),
        json!({"input": [{"role": "user", "content": [{"type": "input_file", "file_data": "https://example.com/a.pdf"}]}]}),
        json!({"input": [{"role": "user", "content": [{"type": "input_file", "file_data": "http://example.com/a.pdf"}]}]}),
        json!({"contents": [{"parts": [{"fileData": {"fileUri": "https://example.com/a.pdf"}}]}]}),
    ] {
        assert!(is_remote_state_required(&blocked), "should block {blocked}");
    }
}
