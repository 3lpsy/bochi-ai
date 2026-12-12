use super::{
    input::{codex_frame, is_inline_request},
    provider::{backfill_output, error_status, record_output_item},
    turn::parse_output_limit,
};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn codex_frame_strips_stream_field_injected_by_http_adapter() {
    let mut frame = json!({
        "type": "response.create",
        "model": "codex-model",
        "input": "hello",
        "event_id": "evt_1"
    });
    codex_frame(&mut frame, "gpt-5-codex").ok().unwrap();
    assert!(frame.get("stream").is_none());
    assert_eq!(frame["type"], "response.create");
    assert_eq!(frame["event_id"], "evt_1");
}

#[test]
fn output_limit_accepts_null_and_realtime_inf() {
    assert_eq!(parse_output_limit(None, 4096, false).ok(), Some(4096));
    assert_eq!(
        parse_output_limit(Some(&json!(null)), 4096, false).ok(),
        Some(4096)
    );
    assert_eq!(
        parse_output_limit(Some(&json!("inf")), 4096, true).ok(),
        Some(4096)
    );
    assert!(parse_output_limit(Some(&json!("inf")), 4096, false).is_err());
    assert!(parse_output_limit(Some(&json!(0)), 4096, true).is_err());
}

#[test]
fn output_item_accumulation_backfills_empty_completed_response() {
    let mut items = BTreeMap::new();
    let mut bytes = 0;
    let item = json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "hi"}]});
    record_output_item(
        &json!({"type": "response.output_item.done", "output_index": 0, "item": item}),
        &mut items,
        &mut bytes,
    )
    .ok()
    .unwrap();
    let mut completed = json!({"type": "response.completed", "response": {"id": "r1", "status": "completed", "output": []}});
    backfill_output(&mut completed, &mut items).ok().unwrap();
    assert_eq!(completed["response"]["output"].as_array().unwrap().len(), 1);
    assert_eq!(completed["response"]["output"][0]["role"], "assistant");
}

#[test]
fn error_status_classifies_realtime_frames_without_numeric_status() {
    assert_eq!(
        error_status(&json!({"type": "error", "error": {"type": "invalid_request_error"}})),
        400
    );
    assert_eq!(
        error_status(&json!({"type": "error", "error": {"code": "rate_limit_exceeded"}})),
        429
    );
    assert_eq!(
        error_status(&json!({"type": "error", "error": {"type": "server_error"}})),
        503
    );
}

#[test]
fn inline_request_allows_base64_media_and_rejects_remote_references() {
    for allowed in [
        json!({"input": [{"role": "user", "content": [
            {"type": "input_image", "image_url": "data:image/png;base64,AAAA"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "file_data": "data:application/pdf;base64,JVBERi0", "filename": "a.pdf"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "file_data": "JVBERi0x", "filename": "a.pdf"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_audio", "input_audio": {"data": "AAAA", "format": "wav"}}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_audio", "data": "AAAA", "format": "wav"}
        ]}]}),
        json!({"input": [{"type": "function_call_output", "call_id": "c1", "output": [
            {"type": "input_text", "text": "screenshot"},
            {"type": "input_image", "image_url": "data:image/jpeg;base64,AAAA"}
        ]}]}),
    ] {
        assert!(is_inline_request(&allowed), "should allow {allowed}");
    }
    for rejected in [
        json!({"input": [{"type": "item_reference", "id": "item_1"}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_image", "image_url": "https://example.com/a.png"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_image", "file_id": "file-1"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "file_id": "file-1"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "file_url": "https://example.com/a.pdf"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_file", "file_data": "https://example.com/a.pdf"}
        ]}]}),
        json!({"input": [{"role": "user", "content": [
            {"type": "input_audio", "input_audio": {"data": "https://example.com/a.wav", "format": "wav"}}
        ]}]}),
    ] {
        assert!(!is_inline_request(&rejected), "should reject {rejected}");
    }
}
