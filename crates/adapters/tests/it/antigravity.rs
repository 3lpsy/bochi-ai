use bochi_ai_adapters::{AdapterError, prepare, translate};
use bytes::Bytes;
use futures_util::{TryStreamExt, stream};
use serde_json::{Value, json};

async fn reply(plan: bochi_ai_adapters::Reply, chunks: &[Value]) -> Result<String, AdapterError> {
    let source: String = chunks
        .iter()
        .map(|c| format!("data: {c}\r\n\r\n"))
        .collect();
    let fragments = source
        .as_bytes()
        .chunks(11)
        .map(|b| Ok::<_, ()>(Bytes::copy_from_slice(b)))
        .collect::<Vec<_>>();
    let data = translate(plan, stream::iter(fragments))
        .try_collect::<Vec<Bytes>>()
        .await?
        .concat();
    Ok(String::from_utf8(data).unwrap())
}

#[test]
fn a_chat_request_goes_to_the_streaming_operation_as_the_antigravity_client() {
    let chat = json!({"messages":[{"role":"system","content":"Be brief."},
        {"role":"user","content":"Forecast for Lyon?"}],"max_completion_tokens":300});
    let r = prepare(
        "antigravity",
        "/v1/chat/completions",
        chat,
        "gemini-x",
        Some("ada-lab-4821"),
    )
    .unwrap();
    assert_eq!(
        (r.path.as_str(), r.query),
        ("/v1internal:streamGenerateContent", Some("alt=sse"))
    );
    assert!(
        r.headers
            .iter()
            .any(|(k, v)| *k == "user-agent" && v.starts_with("antigravity/"))
    );
    assert_eq!(r.body["project"], "ada-lab-4821");
    assert_eq!(
        r.body["request"]["generationConfig"]["maxOutputTokens"],
        300
    );
    assert_eq!(
        r.body["request"]["systemInstruction"]["parts"][0]["text"],
        "Be brief."
    );
    assert!(matches!(
        prepare(
            "antigravity",
            "/v1/messages",
            json!({"messages":[]}),
            "gemini-x",
            None
        ),
        Err(AdapterError::Unsupported(_))
    ));
}

#[tokio::test]
async fn streamed_text_and_a_tool_call_become_chat_chunks_with_usage() {
    let plan = prepare(
        "antigravity",
        "/v1/chat/completions",
        json!({"messages":[{"role":"user","content":"hi"}],"stream":true,
            "stream_options":{"include_usage":true}}),
        "gemini-x",
        None,
    )
    .unwrap()
    .reply;
    let chunks = [
        json!({"response":{"responseId":"r-1","modelVersion":"gemini-x","candidates":[{"content":
            {"role":"model","parts":[{"thought":true,"text":"planning"},{"text":"Check"}]}}]}}),
        json!({"response":{"candidates":[{"content":{"parts":[{"text":"ing."},
            {"functionCall":{"name":"weather","args":{"city":"Lyon"}},"thoughtSignature":"sig"}]},
            "finishReason":"STOP"}]}}),
        json!({"response":{"usageMetadata":{"promptTokenCount":9,"candidatesTokenCount":4,
            "thoughtsTokenCount":3,"cachedContentTokenCount":2,"totalTokenCount":16}}}),
    ];
    let rows = reply(plan, &chunks).await.unwrap();
    let values: Vec<Value> = rows
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|s| serde_json::from_str(s).ok())
        .collect();
    let text: String = values
        .iter()
        .filter_map(|v| v["choices"][0]["delta"]["content"].as_str())
        .collect();
    assert_eq!(text, "Checking.");
    let call: String = values
        .iter()
        .filter_map(|v| v["choices"][0]["delta"]["tool_calls"][0]["function"]["arguments"].as_str())
        .collect();
    assert_eq!(
        serde_json::from_str::<Value>(&call).unwrap(),
        json!({"city":"Lyon"})
    );
    assert!(
        values
            .iter()
            .any(|v| v["choices"][0]["finish_reason"] == "tool_calls")
    );
    let usage = values.iter().find(|v| v["usage"].is_object()).unwrap();
    assert_eq!(
        (
            &usage["usage"]["prompt_tokens"],
            &usage["usage"]["completion_tokens"]
        ),
        (&json!(9), &json!(7))
    );
    assert!(rows.ends_with("data: [DONE]\n\n"));
}

#[tokio::test]
async fn a_nonstreaming_caller_gets_one_reply_and_a_cut_stream_is_an_error() {
    let plan = || {
        prepare(
            "antigravity",
            "/v1/responses",
            json!({"input":"hi"}),
            "gemini-x",
            None,
        )
        .unwrap()
        .reply
    };
    let text = json!({"response":{"candidates":[{"content":{"parts":[{"text":"Hello"}]}}]}});
    let end = json!({"response":{"candidates":[{"finishReason":"STOP"}]}});
    let whole: Value =
        serde_json::from_str(&reply(plan(), &[text.clone(), end]).await.unwrap()).unwrap();
    assert_eq!(whole["status"], "completed");
    assert_eq!(whole["model"], "gemini-x");
    assert_eq!(whole["output"][0]["content"][0]["text"], "Hello");
    assert!(reply(plan(), std::slice::from_ref(&text)).await.is_err());
}
