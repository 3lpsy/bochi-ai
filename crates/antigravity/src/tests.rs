use crate::{Error, Events, to_generate};
use serde_json::{Value, json};

fn feed(chunks: &[Value]) -> Result<Vec<Value>, Error> {
    let mut events = Events::default();
    let mut out = vec![];
    for chunk in chunks {
        out.extend(events.feed(chunk.clone())?);
    }
    out.extend(events.finish()?);
    Ok(out)
}

#[test]
fn a_responses_request_becomes_a_generate_content_envelope_for_the_project() {
    let body = json!({
        "instructions":"Be brief.",
        "input":[
            {"role":"user","content":[{"type":"input_text","text":"Forecast for Lyon?"},
                {"type":"input_image","image_url":"data:image/png;base64,AAAA"}]},
            {"type":"function_call","call_id":"call-1","name":"weather","arguments":"{\"city\":\"Lyon\"}"},
            {"type":"function_call_output","call_id":"call-1","output":"sunny"}],
        "tools":[{"type":"function","name":"weather","description":"Look up weather",
            "parameters":{"type":"object","properties":{"city":{"type":"string"}}}}],
        "tool_choice":{"type":"function","name":"weather"},
        "temperature":0.2,"max_output_tokens":300,"stop":"END","text":{"format":{"type":"json_object"}}
    });
    let envelope = to_generate(&body, "gemini-x", Some("ada-lab-4821")).unwrap();
    assert_eq!(
        (
            &envelope["project"],
            &envelope["model"],
            &envelope["requestType"]
        ),
        (&json!("ada-lab-4821"), &json!("gemini-x"), &json!("agent"))
    );
    assert!(
        envelope["requestId"]
            .as_str()
            .unwrap()
            .starts_with("agent/")
    );
    let request = &envelope["request"];
    assert_eq!(
        request["systemInstruction"]["parts"][0]["text"],
        "Be brief."
    );
    let turns = request["contents"].as_array().unwrap();
    let roles: Vec<_> = turns.iter().map(|t| t["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["user", "model", "user"]);
    assert_eq!(
        turns[0]["parts"][1]["inlineData"],
        json!({"mimeType":"image/png","data":"AAAA"})
    );
    assert_eq!(turns[1]["parts"][0]["functionCall"]["args"]["city"], "Lyon");
    assert_eq!(
        turns[2]["parts"][0]["functionResponse"],
        json!({"id":"call-1","name":"weather","response":{"result":"sunny"}})
    );
    let declared = &request["tools"][0]["functionDeclarations"][0];
    assert_eq!(
        declared["parametersJsonSchema"]["properties"]["city"]["type"],
        "string"
    );
    assert_eq!(
        request["toolConfig"]["functionCallingConfig"],
        json!({"mode":"ANY","allowedFunctionNames":["weather"]})
    );
    assert_eq!(
        request["generationConfig"],
        json!({"temperature":0.2,"maxOutputTokens":300,"stopSequences":["END"],
            "responseMimeType":"application/json"})
    );
}

#[test]
fn one_conversation_keeps_one_session_and_no_project_is_invented() {
    let session = |text: &str| {
        let envelope = to_generate(&json!({"input":text}), "gemini-x", None).unwrap();
        assert!(envelope.get("project").is_none());
        let id = envelope["request"]["sessionId"]
            .as_str()
            .unwrap()
            .to_owned();
        id.parse::<i64>().unwrap();
        id
    };
    assert_eq!(session("hello"), session("hello"));
    assert_ne!(session("hello"), session("goodbye"));
}

#[test]
fn inputs_the_upstream_cannot_take_are_refused() {
    let refused = |body: Value| to_generate(&body, "gemini-x", None).is_err();
    assert!(refused(json!({"input":"hi","previous_response_id":"r"})));
    assert!(refused(json!({"input":"hi","store":true})));
    assert!(refused(
        json!({"input":"hi","tools":[{"type":"web_search"}]})
    ));
    assert!(refused(
        json!({"input":"hi","text":{"format":{"type":"json_schema","schema":{}}}})
    ));
    assert!(refused(
        json!({"input":[{"type":"function_call_output","call_id":"x","output":"y"}]})
    ));
    assert!(refused(json!({"input":[{"role":"user","content":[
        {"type":"input_image","image_url":"https://example.test/a.png"}]}]})));
    assert!(refused(
        json!({"input":[{"role":"user","content":"a"},{"role":"system","content":"b"}]})
    ));
}

#[test]
fn text_and_a_tool_call_become_responses_items_with_billed_thinking() {
    let events = feed(&[
        json!({"response":{"responseId":"r-1","modelVersion":"gemini-x","candidates":[{"content":
            {"role":"model","parts":[{"thought":true,"text":"planning"},{"text":"Check"}]}}]}}),
        json!({"response":{"candidates":[{"content":{"parts":[{"text":"ing."},
            {"functionCall":{"name":"weather","args":{"city":"Lyon"}},"thoughtSignature":"sig"}]},
            "finishReason":"STOP"}]}}),
        json!({"response":{"usageMetadata":{"promptTokenCount":9,"candidatesTokenCount":4,
            "thoughtsTokenCount":3,"cachedContentTokenCount":2}}}),
    ])
    .unwrap();
    let kinds: Vec<_> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(kinds.first(), Some(&"response.created"));
    assert_eq!(kinds.last(), Some(&"response.completed"));
    for (n, event) in events.iter().enumerate() {
        assert_eq!(event["sequence_number"], n);
    }
    let done = &events.last().unwrap()["response"];
    assert_eq!(done["id"], "r-1");
    assert_eq!(done["output"][0]["content"][0]["text"], "Checking.");
    let call = &done["output"][1];
    assert_eq!(
        (&call["type"], &call["name"]),
        (&json!("function_call"), &json!("weather"))
    );
    assert_eq!(call["arguments"], "{\"city\":\"Lyon\"}");
    assert!(call["call_id"].as_str().unwrap().starts_with("call_"));
    assert_eq!(
        done["usage"],
        json!({"input_tokens":9,"output_tokens":7,"total_tokens":16,
            "input_tokens_details":{"cached_tokens":2},"output_tokens_details":{"reasoning_tokens":3}})
    );
}

#[test]
fn a_reply_ends_on_its_finish_reason_and_a_cut_stream_never_succeeds() {
    let text = json!({"response":{"candidates":[{"content":{"parts":[{"text":"Hel"}]}}]}});
    let capped = json!({"response":{"candidates":[{"content":{"parts":[{"text":"lo"}]},
        "finishReason":"MAX_TOKENS"}]}});
    // Usage never arrives: the stream's end settles a reply that has its finish reason.
    let events = feed(&[text.clone(), capped]).unwrap();
    let last = events.last().unwrap();
    assert_eq!(last["type"], "response.incomplete");
    assert_eq!(
        last["response"]["incomplete_details"]["reason"],
        "max_output_tokens"
    );
    assert_eq!(last["response"]["output"][0]["content"][0]["text"], "Hello");
    assert!(matches!(
        feed(std::slice::from_ref(&text)),
        Err(Error::Upstream)
    ));
    let failed = json!({"error":{"code":429,"status":"RESOURCE_EXHAUSTED"}});
    assert!(feed(&[text.clone(), failed]).is_err());
    let odd = json!({"response":{"candidates":[{"finishReason":"MALFORMED_FUNCTION_CALL"}],
        "usageMetadata":{}}});
    assert!(feed(&[text, odd]).is_err());
}

#[test]
fn empty_tools_are_omitted_and_empty_call_arguments_become_empty_object() {
    let body = json!({
        "input": [
            {"role":"user","content":"ping"},
            {"type":"function_call","call_id":"c1","name":"noop","arguments":""},
            {"type":"function_call_output","call_id":"c1","output":"ok"}
        ],
        "tools": []
    });
    let envelope = to_generate(&body, "gemini-x", None).unwrap();
    assert!(envelope["request"].get("tools").is_none());
    assert_eq!(
        envelope["request"]["contents"][1]["parts"][0]["functionCall"]["args"],
        json!({})
    );
}

#[test]
fn unspecified_finish_reason_is_ignored_and_model_backfills_or_falls_back() {
    let chunks = [
        json!({"response":{"candidates":[{"content":{"parts":[{"text":"Hi"}]},
            "finishReason":"FINISH_REASON_UNSPECIFIED"}],"usageMetadata":{"promptTokenCount":1}}}),
        json!({"response":{"modelVersion":"gemini-late","candidates":[{"content":{"parts":[{"text":"!"}]},
            "finishReason":""}]}}),
        json!({"response":{"candidates":[{"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":1,"candidatesTokenCount":2}}}),
    ];
    let events = feed(&chunks).unwrap();
    let done = &events.last().unwrap()["response"];
    assert_eq!(done["status"], "completed");
    assert_eq!(done["model"], "gemini-late");
    assert_eq!(done["output"][0]["content"][0]["text"], "Hi!");

    let mut fallback = Events::with_model("gemini-fallback");
    let mut out = vec![];
    out.extend(
        fallback
            .feed(json!({"response":{"candidates":[{"content":{"parts":[{"text":"ok"}]},"finishReason":"STOP"}]}}))
            .unwrap(),
    );
    out.extend(fallback.finish().unwrap());
    assert_eq!(out[0]["response"]["model"], "gemini-fallback");
    assert_eq!(out.last().unwrap()["response"]["model"], "gemini-fallback");
}

#[test]
fn inline_files_audio_normalized_data_urls_and_multimodal_tool_outputs_translate() {
    let body = json!({
        "input": [
            {"role": "user", "content": [
                {"type": "input_image", "image_url": "DATA:IMAGE/WEBP;charset=utf-8;BASE64,UklGRg=="},
                {"type": "input_file", "file_data": "data:application/pdf;name=doc.pdf;base64,JVBERi0="},
                {"type": "input_audio", "input_audio": {"data": "SUQz", "format": "mp3"}}
            ]},
            {"type": "function_call", "call_id": "c1", "name": "capture", "arguments": "{}"},
            {"type": "function_call_output", "call_id": "c1", "output": [
                {"type": "input_text", "text": "captured page"},
                {"type": "input_image", "image_url": "data:image/png;base64,AAAA"},
                {"type": "input_file", "file_data": "JVBERi0x", "filename": "page.pdf"}
            ]}
        ]
    });
    let envelope = to_generate(&body, "gemini-x", None).unwrap();
    let turns = envelope["request"]["contents"].as_array().unwrap();
    assert_eq!(
        turns[0]["parts"],
        json!([
            {"inlineData": {"mimeType": "image/webp", "data": "UklGRg=="}},
            {"inlineData": {"mimeType": "application/pdf", "data": "JVBERi0="}},
            {"inlineData": {"mimeType": "audio/mpeg", "data": "SUQz"}}
        ])
    );
    assert_eq!(
        turns[2]["parts"],
        json!([
            {"functionResponse": {"id": "c1", "name": "capture", "response": {"result": "captured page"}}},
            {"inlineData": {"mimeType": "image/png", "data": "AAAA"}},
            {"inlineData": {"mimeType": "application/pdf", "data": "JVBERi0x"}}
        ])
    );
    assert!(
        to_generate(
            &json!({"input": [{"role": "user", "content": [{"type": "input_file", "file_id": "file-1"}]}]}),
            "gemini-x",
            None,
        )
        .is_err()
    );
}
