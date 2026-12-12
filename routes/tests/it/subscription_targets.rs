use super::subscription_connect::{Harness, pasted, send};
use axum::http::StatusCode;
use serde_json::{Value, json};

async fn put(harness: &Harness, kind: &str, id: &str, data: Value) {
    harness.store.put(kind, id, data, None).await.unwrap();
}

async fn sign_in(harness: &Harness, start: Value) -> (StatusCode, Value) {
    let (s, session) = send(&harness.app, "POST", "/subscriptions/connect", start).await;
    assert_eq!(s, StatusCode::OK, "{session}");
    let state = &session["state"];
    let path = format!(
        "/subscriptions/connect/{}/callback",
        state.as_str().unwrap()
    );
    send(&harness.app, "POST", &path, pasted(state, "c1")).await
}

#[tokio::test]
async fn signing_in_again_keeps_the_account_only_for_the_same_email() {
    let harness = Harness::start().await;
    put(&harness, "providers", "codex", json!({"kind":"codex"})).await;
    let account = |email: &str| json!({"provider":"codex","plan":"plus","email":email});
    put(
        &harness,
        "subscriptions",
        "work",
        account("someone@example.test"),
    )
    .await;
    put(
        &harness,
        "subscriptions",
        "mine",
        account("ada@example.test"),
    )
    .await;

    // The fake provider signs everyone in as ada@example.test.
    let (s, body) = sign_in(&harness, json!({"account":"work"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(body.to_string().contains("different account"), "{body}");

    let (s, done) = sign_in(&harness, json!({"account":"mine"})).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(
        (done["account"].clone(), done["created"].clone()),
        (json!("mine"), json!(false))
    );
    // The provider reports Pro over the stored Plus: the account takes it and says so.
    assert_eq!(
        (done["plan"].clone(), done["previous_plan"].clone()),
        (json!("pro"), json!("plus"))
    );
    let stored = harness
        .store
        .get("subscriptions", "mine")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.data["plan"], "pro");
    assert_eq!(harness.store.list("subscriptions").await.unwrap().len(), 2);
    harness.stop().await;
}

#[tokio::test]
async fn a_detected_plan_change_moves_the_account_between_pools() {
    let harness = Harness::start().await;
    put(&harness, "providers", "codex", json!({"kind":"codex"})).await;
    let account = json!({"provider":"codex","plan":"plus","email":"ada@example.test"});
    put(&harness, "subscriptions", "mine", account).await;
    let pool =
        |plan: &str, members: Value| json!({"provider":"codex","plan":plan,"members":members});
    put(
        &harness,
        "pools",
        "plus-pool",
        pool("plus", json!([{"account":"mine"}])),
    )
    .await;
    put(&harness, "pools", "pro-pool", pool("pro", json!([]))).await;
    let model = json!({"target":"pool:plus-pool","upstream_model":"gpt","max_output_tokens":10,"enabled":true});
    put(&harness, "models", "gpt", model).await;

    // The fake provider reports Pro: the account leaves the Plus pool and joins the one Pro pool.
    let (s, done) = sign_in(&harness, json!({"account":"mine"})).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(
        done["pool_moves"],
        json!({"left_pools":["plus-pool"],"joined_pool":"pro-pool","stranded_models":["gpt"]})
    );
    for (id, members) in [
        ("plus-pool", json!([])),
        ("pro-pool", json!([{"account":"mine","weight":1}])),
    ] {
        let row = harness.store.get("pools", id).await.unwrap().unwrap();
        assert_eq!(row.data["members"], members, "{id}");
    }
    harness.stop().await;
}

#[tokio::test]
async fn a_disabled_provider_refuses_sign_in_instead_of_adding_another() {
    let harness = Harness::start().await;
    put(
        &harness,
        "providers",
        "claude",
        json!({"kind":"claude","enabled":false}),
    )
    .await;
    let (s, body) = send(
        &harness.app,
        "POST",
        "/subscriptions/connect",
        json!({"kind":"claude"}),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(body.to_string().contains("disabled"), "{body}");
    assert_eq!(harness.store.list("providers").await.unwrap().len(), 1);
    harness.stop().await;
}

#[tokio::test]
async fn an_uploaded_credential_file_creates_its_account() {
    let harness = Harness::start().await;
    let file = json!({"type":"codex","access_token":"upload-access","refresh_token":"upload-refresh",
        "email":"Bob@Example.test","expired":"2030-01-01T00:00:00Z"});
    let (s, done) = send(
        &harness.app,
        "POST",
        "/subscriptions/import",
        json!({"kind":"codex","credential":file}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(done["account"], "codex-bob-example-test");
    assert_eq!(
        (done["created"].clone(), done["provider"].clone()),
        (json!(true), json!("codex"))
    );
    let wrong = json!({"kind":"claude","credential":{"tokens":{"access_token":"x"}}});
    let (s, _) = send(&harness.app, "POST", "/subscriptions/import", wrong).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    harness.stop().await;
}

#[tokio::test]
async fn a_claude_file_without_an_email_lands_where_the_operator_says() {
    let harness = Harness::start().await;
    let file = json!({"claudeAiOauth":{"accessToken":"file-access","refreshToken":"file-refresh",
        "expiresAt":1900000000000i64,"subscriptionType":"max","rateLimitTier":"default_claude_max_20x"}});
    let import = |into: Value| {
        let mut body = json!({"kind":"claude","credential":file.clone()});
        if !into.is_null() {
            body["into"] = into;
        }
        body
    };
    // The first account needs no answer; its plan comes from the file.
    let (s, first) = send(
        &harness.app,
        "POST",
        "/subscriptions/import",
        import(Value::Null),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{first}");
    assert_eq!(
        (first["plan"].clone(), first["plan_source"].clone()),
        (json!("max_20x"), json!("detected"))
    );
    let account = first["account"].as_str().unwrap().to_owned();

    // Importing it again asks instead of making a duplicate.
    let (s, body) = send(
        &harness.app,
        "POST",
        "/subscriptions/import",
        import(Value::Null),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["code"],
        bochi_ai_wire_subscriptions::IMPORT_NEEDS_ACCOUNT
    );
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|m| m.starts_with("This file names no account"))
    );
    let (s, again) = send(
        &harness.app,
        "POST",
        "/subscriptions/import",
        import(json!({"account": account})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{again}");
    assert_eq!(
        (again["account"].as_str(), again["created"].clone()),
        (Some(account.as_str()), json!(false))
    );
    let (s, new) = send(
        &harness.app,
        "POST",
        "/subscriptions/import",
        import(json!("new")),
    )
    .await;
    assert_eq!((s, new["created"].clone()), (StatusCode::OK, json!(true)));
    assert_eq!(harness.store.list("subscriptions").await.unwrap().len(), 2);
    harness.stop().await;
}
