use super::{Payload, is_json_credential_exposed, json_byte_len};
use axum::{body::Body, http::HeaderMap};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::json;

fn model(max_output: u32) -> ModelDeploymentConfigData {
    serde_json::from_value(json!({
        "target": "provider:test",
        "upstream_model": "up",
        "enabled": true,
        "max_output_tokens": max_output,
    }))
    .unwrap()
}

#[tokio::test]
async fn content_type_matching_is_case_insensitive_and_trimmed() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "content-type",
        "  Application/JSON ; charset=utf-8".parse().unwrap(),
    );
    let (payload, _) = Payload::read(Body::from(r#"{"model":"m"}"#), &headers)
        .await
        .ok()
        .unwrap();
    assert_eq!(payload.model(), Some("m"));
    assert_eq!(payload.size(), 13);
}

#[test]
fn input_bound_clamps_raw_bytes_to_model_limit_instead_of_rejecting() {
    let huge = "a".repeat(20_000);
    let payload = Payload::json(json!({"model": "m", "input": huge}));
    assert_eq!(payload.input_bound("/v1/responses", 4096), 4096);
}

#[test]
fn prepare_handles_input_tokens_endpoint_null_fields_and_preserves_include_usage() {
    let m = model(100);
    let mut count_req = Payload::json(json!({"model": "m", "input": "hello"}));
    assert_eq!(
        count_req.prepare("/v1/responses/input_tokens", &m).ok(),
        Some(0)
    );

    let mut chat = Payload::json(json!({
        "model": "m",
        "stream": true,
        "max_tokens": null,
        "n": null,
        "stream_options": {"include_usage": false},
        "messages": [{"role": "user", "content": "hi"}]
    }));
    assert_eq!(chat.prepare("/v1/chat/completions", &m).ok(), Some(100));
    let Payload::Json(v) = chat else {
        panic!("expected json");
    };
    assert!(v.get("max_tokens").is_none());
    assert!(v.get("n").is_none());
    assert_eq!(v["max_completion_tokens"], 100);
    assert_eq!(v["stream_options"]["include_usage"], false);

    let mut null_so = Payload::json(json!({
        "model": "m",
        "stream": true,
        "stream_options": null,
        "messages": [{"role": "user", "content": "hi"}]
    }));
    assert!(null_so.prepare("/v1/chat/completions", &m).is_ok());
}

#[test]
fn credential_scan_and_byte_len_match_serialized_json() {
    let clean = json!({"messages": [{"role": "user", "content": "hello world"}]});
    assert!(!is_json_credential_exposed(&clean));
    assert_eq!(json_byte_len(&clean), clean.to_string().len() as u64);

    let exposed = json!({"messages": [{"role": "user", "content": "token: sk-proj-abc"}]});
    assert!(is_json_credential_exposed(&exposed));
}

#[tokio::test]
async fn non_inference_form_and_gemini_non_generation_paths_stay_bounded() {
    let m = model(8192);
    let mut headers = HeaderMap::new();
    headers.insert(
        "content-type",
        "multipart/form-data; boundary=b".parse().unwrap(),
    );
    let raw = b"--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\r\nhi\r\n--b--\r\n";

    // Non-inference multipart uploads bound to 0 and do not inject a model field.
    let (mut files_form, _) = Payload::read(Body::from(&raw[..]), &headers)
        .await
        .ok()
        .unwrap();
    assert_eq!(files_form.input_bound("/v1/files", 1_000_000), 0);
    assert_eq!(files_form.prepare("/v1/files", &m).ok(), Some(0));
    assert_eq!(files_form.model(), None);

    // Inference multipart forms use a modest bounded estimate instead of 1M max_input_tokens.
    let (mut audio_form, _) = Payload::read(Body::from(&raw[..]), &headers)
        .await
        .ok()
        .unwrap();
    assert_eq!(
        audio_form.input_bound("/v1/audio/transcriptions", 1_000_000),
        2048
    );
    assert_eq!(
        audio_form.prepare("/v1/audio/transcriptions", &m).ok(),
        Some(2048)
    );
    assert_eq!(audio_form.model(), Some("up"));

    // Non-inference JSON and Gemini Files API bound to 0.
    let mut batch = Payload::json(json!({"endpoint": "/v1/chat/completions"}));
    assert_eq!(batch.input_bound("/v1/batches", 1_000_000), 0);
    assert_eq!(batch.prepare("/v1/batches", &m).ok(), Some(0));
    assert_eq!(Payload::Empty.input_bound("/v1beta/files", 1_000_000), 0);

    // Gemini non-generation actions do not inject generationConfig.
    for path in [
        "/v1beta/models/g:countTokens",
        "/v1beta/models/g:embedContent",
        "/v1beta/models/g:batchEmbedContents",
    ] {
        let mut req = Payload::json(json!({"contents": []}));
        assert_eq!(req.prepare(path, &m).ok(), Some(0), "{path}");
        let Payload::Json(v) = req else {
            panic!("expected json");
        };
        assert!(v.get("generationConfig").is_none(), "{path}");
    }
    let mut predict = Payload::json(json!({"instances": [{"prompt": "cat"}]}));
    assert_eq!(
        predict.prepare("/v1beta/models/imagen:predict", &m).ok(),
        Some(2048)
    );
    let Payload::Json(v) = predict else {
        panic!("expected json");
    };
    assert!(v.get("generationConfig").is_none());
}
