use super::fixture::App;
use bochi_ai_continuations::{self as history, Error};
use serde_json::json;

#[tokio::test]
async fn encrypted_turn_replays_tools_only_for_its_owner_model_and_lifetime() {
    let app = App::new().await;
    let capture = app.capture(json!("private member question")).await;
    let mut reply = json!({"id":"upstream-id","status":"completed","output":[{"type":"message","role":"assistant","content":[{"type":"output_text","text":"response sentinel"}]},{"type":"function_call","id":"foreign_item_93","call_id":"call-1","name":"lookup","arguments":"{}"}]});
    capture.rewrite(&mut reply);
    capture.save(&reply).await.unwrap();
    let archived = app
        .store
        .get("response_history", capture.id())
        .await
        .unwrap()
        .unwrap();
    assert!(
        !archived
            .data
            .to_string()
            .contains("private member question")
    );
    assert!(!archived.data.to_string().contains("response sentinel"));
    let snapshot = history::get(&app.store, "red", "k1", capture.id())
        .await
        .unwrap();
    let page = history::list_inputs(&snapshot, None, None, "asc", 1).unwrap();
    assert_eq!(
        page["data"][0]["content"][0]["text"],
        "private member question"
    );
    let next = history::list_inputs(&snapshot, page["last_id"].as_str(), None, "asc", 1).unwrap();
    assert_eq!(next["data"], json!([]));
    let mut next = json!({"store":true,"previous_response_id":capture.id(),"input":[{"type":"function_call_output","call_id":"call-1","output":"tool result"}]});
    let mut foreign = next.clone();
    assert!(matches!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "beta",
            &mut foreign,
            false,
            &mut None
        )
        .await,
        Err(Error::Missing)
    ));
    let mut session_id = None;
    let c2 = history::prepare(
        &app.store,
        "red",
        "k1",
        "alpha",
        &mut next,
        false,
        &mut session_id,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(session_id.as_deref(), Some(capture.id()));
    assert!(next.get("previous_response_id").is_none() && next["store"] == false);
    assert_eq!(next["input"][2]["call_id"], "call-1");
    assert!(next["input"][2].get("id").is_none());
    assert_eq!(next["input"][3]["output"], "tool result");
    let mut completed = json!({"id":"other","status":"completed","output":[]});
    c2.rewrite(&mut completed);
    c2.save(&completed).await.unwrap();
    assert_eq!(completed["previous_response_id"], capture.id());
    let mut last = json!({"input":"last", "previous_response_id":c2.id(), "store":false});
    let mut session_id = None;
    assert!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "alpha",
            &mut last,
            false,
            &mut session_id
        )
        .await
        .unwrap()
        .is_none()
    );
    assert_eq!(session_id.as_deref(), Some(capture.id()));
    for (team, key) in [("red", "k2"), ("blue", "k1")] {
        assert!(matches!(
            history::get(&app.store, team, key, capture.id()).await,
            Err(Error::Missing)
        ));
        assert!(matches!(
            history::remove(&app.store, team, key, capture.id(), "alpha").await,
            Err(Error::Missing)
        ));
    }
    history::remove(&app.store, "red", "k1", capture.id(), "alpha")
        .await
        .unwrap();
    assert!(matches!(
        history::get(&app.store, "red", "k1", capture.id()).await,
        Err(Error::Missing)
    ));
    let model = app.store.get("models", "alpha").await.unwrap().unwrap();
    app.store
        .delete("models", "alpha", model.version)
        .await
        .unwrap();
    app.store
        .put("models", "alpha", json!({}), None)
        .await
        .unwrap();
    assert!(matches!(
        history::get(&app.store, "red", "k1", c2.id()).await,
        Err(Error::Missing)
    ));
}
#[tokio::test]
async fn expiry_and_opt_in_control_storage_and_forwarding() {
    let app = App::new().await;
    let mut ordinary = json!({"input":"hello","previous_response_id":null});
    assert!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "alpha",
            &mut ordinary,
            false,
            &mut None
        )
        .await
        .unwrap()
        .is_none()
    );
    assert!(ordinary.get("previous_response_id").is_none());
    let mut remote = json!({"previous_response_id":"resp_external","input":"hello"});
    assert!(matches!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "alpha",
            &mut remote,
            false,
            &mut None
        )
        .await,
        Err(Error::Missing)
    ));
    assert!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "alpha",
            &mut remote,
            true,
            &mut None
        )
        .await
        .unwrap()
        .is_none()
    );
    let c = app.capture(json!("hello")).await;
    let mut res = json!({"id":"vendor","status":"completed","output":[]});
    c.rewrite(&mut res);
    c.save(&res).await.unwrap();
    let mut row = app
        .store
        .get("response_history", c.id())
        .await
        .unwrap()
        .unwrap();
    row.data["expires"] = json!(0);
    app.store
        .put("response_history", c.id(), row.data, Some(row.version))
        .await
        .unwrap();
    assert!(matches!(
        history::get(&app.store, "red", "k1", c.id()).await,
        Err(Error::Missing)
    ));
    history::prune(&app.store).await.unwrap();
    assert!(
        app.store
            .get("response_history", c.id())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn replay_preserves_assistant_output_and_refusal_and_skips_hosted_tools() {
    let app = App::new().await;
    let capture = app.capture(json!("first")).await;
    let mut reply = json!({
        "id": "up-1",
        "status": "completed",
        "output": [
            {"type": "web_search_call", "id": "ws_1", "status": "completed"},
            {"type": "file_search_call", "id": "fs_1"},
            {"type": "code_interpreter_call", "id": "ci_1"},
            {"type": "image_generation_call", "id": "ig_1"},
            {"type": "mcp_call", "id": "mcp_1"},
            {"type": "compaction", "id": "cmp_1"},
            {
                "type": "message",
                "role": "assistant",
                "content": [
                    {"type": "output_text", "text": "answer"},
                    {"type": "refusal", "refusal": "cannot comply"}
                ]
            }
        ]
    });
    capture.rewrite(&mut reply);
    capture.save(&reply).await.unwrap();

    let mut next = json!({
        "store": null,
        "previous_response_id": capture.id(),
        "input": "follow-up"
    });
    assert!(
        history::prepare(
            &app.store, "red", "k1", "alpha", &mut next, false, &mut None
        )
        .await
        .unwrap()
        .is_none()
    );
    assert_eq!(
        next["input"][1],
        json!({
            "role": "assistant",
            "content": [
                {"type": "output_text", "text": "answer"},
                {"type": "refusal", "refusal": "cannot comply"}
            ]
        })
    );
    assert_eq!(next["input"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn before_pagination_returns_items_immediately_preceding_cursor() {
    let app = App::new().await;
    let items: Vec<_> = (0..5)
        .map(|i| json!({"type":"message","role":"user","content":[{"type":"input_text","text":format!("m{i}")}]}))
        .collect();
    let capture = app.capture(json!(items)).await;
    let mut reply = json!({"id":"up-1","status":"completed","output":[]});
    capture.rewrite(&mut reply);
    capture.save(&reply).await.unwrap();
    let stored = history::get(&app.store, "red", "k1", capture.id())
        .await
        .unwrap();
    let all = history::list_inputs(&stored, None, None, "asc", 10).unwrap();
    let cursor = all["data"][4]["id"].as_str().unwrap();
    let page = history::list_inputs(&stored, None, Some(cursor), "asc", 2).unwrap();
    let texts: Vec<_> = page["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["content"][0]["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["m2", "m3"]);
    assert_eq!(page["has_more"], true);
}

#[tokio::test]
async fn multimodal_turns_over_one_mib_save_and_replay_until_max_bytes() {
    let app = App::new().await;
    let payload = "A".repeat(2 * 1024 * 1024);
    let capture = app
        .capture(json!([{
            "type": "message",
            "role": "user",
            "content": [{"type": "input_image", "image_url": format!("data:image/png;base64,{payload}")}]
        }]))
        .await;
    let mut reply = json!({
        "id": "up-img",
        "status": "completed",
        "output": [{"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "seen"}]}]
    });
    capture.rewrite(&mut reply);
    capture.save(&reply).await.unwrap();

    let mut follow_up = json!({
        "store": false,
        "previous_response_id": capture.id(),
        "input": "next"
    });
    history::prepare(
        &app.store,
        "red",
        "k1",
        "alpha",
        &mut follow_up,
        false,
        &mut None,
    )
    .await
    .unwrap();
    assert_eq!(follow_up["input"].as_array().unwrap().len(), 3);

    let oversized = "B".repeat(history::MAX_BYTES + 1);
    let mut too_big = json!({"store": true, "input": oversized});
    assert!(matches!(
        history::prepare(
            &app.store,
            "red",
            "k1",
            "alpha",
            &mut too_big,
            false,
            &mut None
        )
        .await,
        Err(Error::Limit)
    ));
}
