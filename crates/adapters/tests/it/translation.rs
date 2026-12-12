use bochi_ai_adapters::{prepare, translate};
use bytes::Bytes;
use futures_util::{StreamExt, TryStreamExt, stream};
use serde_json::{Value, json};

fn event(v: Value) -> String {
    format!("data: {v}\r\n\r\n")
}
#[tokio::test]
async fn claude_tool_events_preserve_call_id_arguments_and_cumulative_usage() {
    let r=prepare("claude","/v1/chat/completions",json!({
        "messages":[{"role":"user","content":"Forecast?"}],"tools":[{"type":"function","function":{"name":"weather","parameters":{"type":"object"}}}],
        "stream":true,"stream_options":{"include_usage":true},"max_completion_tokens":200
    }),"model",None).unwrap();
    assert_eq!(r.path, "/v1/messages");
    assert_eq!(r.body["max_tokens"], 200);
    assert_eq!(r.body["tools"][0]["name"], "weather");
    let source=[
        json!({"type":"message_start","message":{"id":"msg-1","model":"model","usage":{"input_tokens":7,"cache_read_input_tokens":3}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"tool-1","name":"weather","input":{}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"city\":\"Lyon\"}"}}),
        json!({"type":"content_block_stop","index":0}),json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":6}}),
        json!({"type":"message_stop"})
    ].into_iter().map(event).collect::<String>();
    let fragments = source
        .as_bytes()
        .chunks(7)
        .map(|b| Ok::<_, ()>(Bytes::copy_from_slice(b)))
        .collect::<Vec<_>>();
    let data = translate(r.reply, stream::iter(fragments))
        .try_collect::<Vec<Bytes>>()
        .await
        .unwrap()
        .concat();
    let rows = String::from_utf8(data).unwrap();
    let values = rows
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .collect::<Vec<_>>();
    assert_eq!(
        values[1]["choices"][0]["delta"]["tool_calls"][0]["id"],
        "tool-1"
    );
    assert_eq!(
        values[2]["choices"][0]["delta"]["tool_calls"][0]["function"]["arguments"],
        "{\"city\":\"Lyon\"}"
    );
    assert_eq!(values[3]["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(values[4]["usage"]["total_tokens"], 16);
    assert!(rows.ends_with("data: [DONE]\n\n"));
}

#[tokio::test]
async fn codex_nonstream_uses_the_terminal_event_and_disconnect_never_returns_success() {
    let body = json!({"input":"hi","stream":false});
    let r = prepare("codex", "/v1/responses", body.clone(), "model", None).unwrap();
    assert_eq!(r.body["input"][0]["role"], "user");
    assert_eq!(r.body["stream"], true);
    assert_eq!(r.body["store"], false);
    let output = json!({"type":"message","content":[{"type":"output_text","text":"hello"}]});
    let events = event(json!({"type":"response.output_item.done","output_index":0,"item":output}))
        + &event(
            json!({"type":"response.completed","response":{"id":"resp-1","status":"completed","output":[]}}),
        );
    let out = translate(r.reply, stream::iter([Ok::<_, ()>(Bytes::from(events))]))
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    let v: Value = serde_json::from_slice(&out[0]).unwrap();
    assert_eq!(v["output"][0], output);
    let r = prepare(
        "codex",
        "/v1/chat/completions",
        json!({"messages":[{"role":"user","content":"hi"}],"stream":true}),
        "model",
        None,
    )
    .unwrap();
    let one =
        event(json!({"type":"response.created","response":{"id":"r","model":"m","created_at":1}}));
    let converted = translate(r.reply, stream::iter([Ok::<_, ()>(Bytes::from(one))]));
    futures_util::pin_mut!(converted);
    assert!(converted.next().await.unwrap().is_ok());
    assert!(converted.next().await.unwrap().is_err());
}

#[test]
fn unsupported_caps_fail_before_dispatch_and_native_compact_stays_json() {
    assert!(
        prepare(
            "codex",
            "/v1/responses",
            json!({"input":"hi","max_output_tokens":3}),
            "model",
            None,
        )
        .is_err()
    );
    assert!(
        prepare(
            "claude",
            "/v1/responses",
            json!({"input":"hi","previous_response_id":"r"}),
            "model",
            None,
        )
        .is_err()
    );
    let p = prepare(
        "codex",
        "/v1/responses/compact",
        json!({"input":"hi"}),
        "model",
        None,
    )
    .unwrap();
    assert_eq!(p.path, "/v1/responses/compact");
    assert!(p.reply.is_passthrough());
    assert!(p.body.get("stream").is_none());
}

#[test]
fn chat_and_anthropic_edge_cases_normalize_nulls_tools_and_refusals() {
    let chat = json!({
        "n": null,
        "max_tokens": null,
        "max_completion_tokens": null,
        "reasoning_effort": null,
        "messages": [
            {"role": "user", "name": "alice", "content": "hi"},
            {"role": "assistant", "content": "", "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "ping", "arguments": ""}}
            ]},
            {"role": "tool", "tool_call_id": "c1", "content": [{"type": "text", "text": "pong"}]},
            {"role": "assistant", "content": null, "refusal": "nope"},
            {"role": "assistant", "content": [{"type": "refusal", "refusal": "still no"}]}
        ],
        "tools": [{"type": "function", "function": {"name": "ping", "parameters": null}}],
        "tool_choice": "none",
        "parallel_tool_calls": false
    });
    let codex = prepare("codex", "/v1/chat/completions", chat, "m", None).unwrap();
    let input = codex.body["input"].as_array().unwrap();
    assert_eq!(input[1]["type"], "function_call");
    assert_eq!(input[2]["output"], "pong");
    assert_eq!(
        input[3]["content"],
        json!([{"type": "refusal", "refusal": "nope"}])
    );
    assert_eq!(
        input[4]["content"],
        json!([{"type": "refusal", "refusal": "still no"}])
    );
    assert!(codex.body.get("reasoning").is_none());

    let claude_chat = prepare(
        "claude",
        "/v1/chat/completions",
        json!({
            "n": null,
            "max_tokens": null,
            "max_completion_tokens": 128,
            "messages": [{"role": "user", "content": "hi"}]
        }),
        "claude-x",
        None,
    )
    .unwrap();
    assert_eq!(claude_chat.body["max_tokens"], 128);

    let claude = prepare(
        "claude",
        "/v1/responses",
        json!({
            "input": [
                {"role": "user", "content": [{"type": "input_text", "text": ""}, {"type": "input_text", "text": "go"}]},
                {"type": "function_call", "call_id": "c1", "name": "ping", "arguments": ""},
                {"type": "function_call_output", "call_id": "c1", "output": "ok"}
            ],
            "tools": [{"type": "function", "name": "ping", "parameters": null}],
            "tool_choice": "none",
            "parallel_tool_calls": false
        }),
        "claude-x",
        None,
    )
    .unwrap();
    assert_eq!(
        claude.body["tools"][0]["input_schema"],
        json!({"type": "object", "properties": {}})
    );
    assert_eq!(claude.body["tool_choice"], json!({"type": "none"}));
    assert_eq!(
        claude.body["messages"][0]["content"],
        json!([{"type": "text", "text": "go"}])
    );
    assert_eq!(claude.body["messages"][1]["content"][0]["input"], json!({}));

    let no_tools = prepare(
        "claude",
        "/v1/responses",
        json!({"input": "hi", "tool_choice": "auto", "parallel_tool_calls": false}),
        "claude-x",
        None,
    )
    .unwrap();
    assert!(no_tools.body.get("tool_choice").is_none());
}

#[tokio::test]
async fn claude_thinking_blocks_and_citations_deltas_are_skipped_cleanly() {
    let r = prepare(
        "claude",
        "/v1/responses",
        json!({"input": "hi", "stream": true}),
        "claude-x",
        None,
    )
    .unwrap();
    let source = [
        json!({"type":"message_start","message":{"id":"msg-2","model":"claude-x","usage":{"input_tokens":5}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hmm"}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"redacted_thinking","data":"abc"}}),
        json!({"type":"content_block_stop","index":1}),
        json!({"type":"content_block_start","index":2,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":"Hi"}}),
        json!({"type":"content_block_delta","index":2,"delta":{"type":"citations_delta","citation":{"type":"char_location"}}}),
        json!({"type":"content_block_stop","index":2}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":3}}),
        json!({"type":"message_stop"}),
    ]
    .into_iter()
    .map(event)
    .collect::<String>();
    let drained = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let drained_flag = drained.clone();
    let upstream = async_stream::stream! {
        yield Ok::<_, ()>(Bytes::from(source));
        drained_flag.store(true, std::sync::atomic::Ordering::SeqCst);
    };
    let out = translate(r.reply, upstream)
        .try_collect::<Vec<Bytes>>()
        .await
        .unwrap()
        .concat();
    let text = String::from_utf8(out).unwrap();
    let events: Vec<Value> = text
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert!(drained.load(std::sync::atomic::Ordering::SeqCst));
    let added = events
        .iter()
        .find(|e| e["type"] == "response.output_item.added")
        .unwrap();
    assert_eq!(added["output_index"], 0);
    let done = events.last().unwrap();
    assert_eq!(done["type"], "response.completed");
    assert_eq!(done["response"]["output"][0]["content"][0]["text"], "Hi");
}

#[test]
fn chat_and_anthropic_translate_files_audio_bare_images_and_multimodal_tool_results() {
    let chat = json!({
        "messages": [
            {"role": "user", "content": [
                {"type": "text", "text": "Inspect these"},
                {"type": "image_url", "image_url": "DATA:IMAGE/PNG;charset=utf-8;BASE64,iVBORw0="},
                {"type": "file", "file": {"file_data": "data:application/pdf;charset=utf-8;base64,JVBERi0=", "filename": "report.pdf"}},
                {"type": "input_file", "file_data": "JVBERi0x", "filename": "SPEC.PDF"}
            ]},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "render", "arguments": "{}"}}
            ]},
            {"role": "tool", "tool_call_id": "c1", "content": [
                {"type": "text", "text": "rendered"},
                {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,/9j/4AAQ"}},
                {"type": "file", "file": {"file_data": "data:application/pdf;base64,JVBERi0=", "filename": "out.pdf"}}
            ]}
        ]
    });

    // Codex keeps Responses input_file, input_image, and array function_call_output.
    let codex = prepare("codex", "/v1/chat/completions", chat.clone(), "gpt-5", None).unwrap();
    let user_parts = codex.body["input"][0]["content"].as_array().unwrap();
    assert_eq!(user_parts[1]["type"], "input_image");
    assert_eq!(
        user_parts[1]["image_url"],
        "DATA:IMAGE/PNG;charset=utf-8;BASE64,iVBORw0="
    );
    assert_eq!(user_parts[2]["type"], "input_file");
    assert_eq!(user_parts[2]["filename"], "report.pdf");
    assert_eq!(user_parts[3]["type"], "input_file");
    assert_eq!(user_parts[3]["filename"], "SPEC.PDF");
    let tool_out = codex.body["input"][2]["output"].as_array().unwrap();
    assert_eq!(tool_out.len(), 3);
    assert_eq!(tool_out[0]["type"], "input_text");
    assert_eq!(tool_out[1]["type"], "input_image");
    assert_eq!(tool_out[2]["type"], "input_file");

    // Claude translates normalized data URLs, inline PDFs (data URL and .pdf raw base64), and multimodal tool_result.
    let claude = prepare("claude", "/v1/chat/completions", chat, "claude-x", None).unwrap();
    let msg0 = claude.body["messages"][0]["content"].as_array().unwrap();
    assert_eq!(
        msg0[1],
        json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "iVBORw0="}})
    );
    assert_eq!(
        msg0[2],
        json!({"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": "JVBERi0="}})
    );
    assert_eq!(
        msg0[3],
        json!({"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": "JVBERi0x"}})
    );
    let tool_res = &claude.body["messages"][2]["content"][0];
    assert_eq!(tool_res["type"], "tool_result");
    let blocks = tool_res["content"].as_array().unwrap();
    assert_eq!(blocks[0], json!({"type": "text", "text": "rendered"}));
    assert_eq!(blocks[1]["type"], "image");
    assert_eq!(blocks[2]["type"], "document");

    // Chat input_audio translates into Responses input_audio and Antigravity inlineData.
    let audio_chat = json!({
        "messages": [{"role": "user", "content": [
            {"type": "input_audio", "input_audio": {"data": "UklGRg==", "format": "wav"}}
        ]}]
    });
    let codex_audio = prepare(
        "codex",
        "/v1/chat/completions",
        audio_chat.clone(),
        "gpt-5",
        None,
    )
    .unwrap();
    assert_eq!(
        codex_audio.body["input"][0]["content"][0],
        json!({"type": "input_audio", "input_audio": {"data": "UklGRg==", "format": "wav"}})
    );
    let ag_audio = prepare(
        "antigravity",
        "/v1/chat/completions",
        audio_chat,
        "gemini-x",
        None,
    )
    .unwrap();
    assert_eq!(
        ag_audio.body["request"]["contents"][0]["parts"][0],
        json!({"inlineData": {"mimeType": "audio/wav", "data": "UklGRg=="}})
    );

    // Remote file_id remains rejected on subscriptions.
    let remote_file = json!({
        "messages": [{"role": "user", "content": [{"type": "file", "file": {"file_id": "file-1"}}]}]
    });
    assert!(
        prepare(
            "codex",
            "/v1/chat/completions",
            remote_file.clone(),
            "gpt-5",
            None
        )
        .is_err()
    );
    assert!(
        prepare(
            "claude",
            "/v1/chat/completions",
            remote_file,
            "claude-x",
            None
        )
        .is_err()
    );
}
