use super::support::{ADMIN, App, headers};
use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn key_mutations_preserve_validation_errors() {
    let app = App::new().await;
    let issued = app.mint().await;
    let admin = headers(ADMIN);
    for path in ["/key/generate", "/key/update"] {
        for (field, value) in [
            ("max_budget", json!("invalid")),
            ("user_id", json!(3)),
            ("budget_id", json!([])),
            ("expires", json!("invalid")),
        ] {
            let mut patch = json!({ "key": issued["id"] });
            patch[field] = value;
            let (status, _, error) = app.request("POST", path, &admin, patch).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{path} {field}");
            assert_eq!(error["error"]["message"], "invalid record");
        }
        for patch in [
            json!({"blocked":1}),
            json!({"unknown":true}),
            json!({"key":1}),
        ] {
            let (status, headers, _) = app.request("POST", path, &admin, patch).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert!(
                headers["content-type"]
                    .to_str()
                    .unwrap()
                    .starts_with("text/plain")
            );
        }
    }
    let (status, _, error) = app
        .request(
            "POST",
            "/key/update",
            &admin,
            json!({"key": issued["id"], "duration":"invalid", "expires":"invalid"}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"]["message"], "invalid duration");
    for patch in [json!({}), json!({"key":null})] {
        let (status, _, error) = app.request("POST", "/key/update", &admin, patch).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["error"]["message"], "invalid key");
    }
    let (status, _, _) = app
        .request(
            "POST",
            "/key/update",
            &admin,
            json!({"key":"vk-missing", "max_budget":"invalid"}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn key_info_preserves_absent_and_null_members_of_existing_rows() {
    let app = App::new().await;
    let issued = app.mint().await;
    let id = issued["id"].as_str().unwrap();
    let row = app.store.get("keys", id).await.unwrap().unwrap();
    let mut data = row.data;
    let fields = data.as_object_mut().unwrap();
    fields.remove("created_at");
    fields.remove("budget_id");
    fields.insert("expires".into(), json!(null));
    app.store
        .put("keys", id, data, Some(row.version))
        .await
        .unwrap();
    let (status, _, result) = app
        .request(
            "GET",
            &format!("/key/info?key={id}"),
            &headers(ADMIN),
            json!(null),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let info = result["info"].as_object().unwrap();
    assert!(!info.contains_key("created_at"));
    assert!(!info.contains_key("budget_id"));
    assert_eq!(info.get("expires"), Some(&serde_json::Value::Null));
    assert_eq!(info["status"], "active");
    assert_eq!(info["key_hash"], issued["key_hash"]);
    assert_eq!(info["token"], issued["key_hash"]);
}
