use super::fixture::App;
use axum::body::Bytes;
use bochi_ai_continuations as history;
use futures_util::{TryStreamExt, stream};
use serde_json::json;
#[tokio::test]
async fn split_events_rewrite_ids_and_save_completed_tool_items() {
    let app = App::new().await;
    let capture = app.capture(json!("q")).await;
    let stream = "id: 2\r\nevent: response.created\r\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"vendor-ID\"}}\r\n\r\ndata: {\"type\":\"response.output_item.done\",\"output_index\":0,\"item\":{\"type\":\"function_call\",\"call_id\":\"tool\",\"name\":\"weather\",\"arguments\":\"{}\"}}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"id\":\"vendor-ID\",\"status\":\"completed\",\"output\":[]}}\n\n";
    let wire = stream::iter(
        stream
            .as_bytes()
            .chunks(3)
            .map(|s| Ok(Bytes::copy_from_slice(s))),
    );
    let result: Vec<_> = history::relay(capture.clone(), wire)
        .try_collect()
        .await
        .unwrap();
    let wire = String::from_utf8(result.concat()).unwrap();
    assert!(!wire.contains("vendor-ID") && wire.contains(capture.id()));
    assert!(wire.contains("event: response.created"));
    let saved = history::get(&app.store, "red", "k1", capture.id())
        .await
        .unwrap();
    assert_eq!(saved.response["output"][0]["name"], "weather");
    let interrupted = app.capture(json!("next")).await;
    let wire = stream::iter([Ok(Bytes::from_static(
        b"data: {\"type\":\"response.created\",\"response\":{\"id\":\"abc\"}}\n\n",
    ))]);
    assert!(
        history::relay(interrupted.clone(), wire)
            .try_collect::<Vec<_>>()
            .await
            .is_err()
    );
    assert!(
        app.store
            .get("response_history", interrupted.id())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn failed_response_event_ends_stream_cleanly_without_saving() {
    let app = App::new().await;
    let capture = app.capture(json!("q")).await;
    let stream = "data: {\"type\":\"response.created\",\"response\":{\"id\":\"vendor-ID\"}}\n\ndata: {\"type\":\"response.failed\",\"response\":{\"id\":\"vendor-ID\",\"status\":\"failed\"}}\n\n";
    let wire = stream::iter([Ok(Bytes::from_static(stream.as_bytes()))]);
    let chunks: Vec<_> = history::relay(capture.clone(), wire)
        .try_collect()
        .await
        .unwrap();
    let text = String::from_utf8(chunks.concat()).unwrap();
    assert!(text.contains("response.failed"));
    assert!(text.contains(capture.id()) && !text.contains("vendor-ID"));
    assert!(
        app.store
            .get("response_history", capture.id())
            .await
            .unwrap()
            .is_none()
    );
}
