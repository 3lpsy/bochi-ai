use super::support::{ADMIN, App, headers};
use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn directory_edits_preserve_patch_presence_and_check_conflicts_first() {
    let app = App::new().await;
    let admin = headers(ADMIN);
    let budget = app.post("/budget/new", json!({"max_budget":2})).await;
    let id = budget["budget_id"].as_str().unwrap();
    let row = app.store.get("budgets", id).await.unwrap().unwrap();
    let mut legacy = row.data;
    let fields = legacy.as_object_mut().unwrap();
    fields.remove("archived");
    fields.insert("old_label".into(), json!("first"));
    app.store
        .put("budgets", id, legacy, Some(row.version))
        .await
        .unwrap();
    let edited = app
        .post(
            "/budget/update",
            json!({"budget_id":id,"max_budget":null,"old_label":"new"}),
        )
        .await;
    assert!(edited.get("archived").is_none());
    assert_eq!(edited.get("max_budget"), Some(&serde_json::Value::Null));
    assert_eq!(edited["old_label"], "new");
    for (path, input, status, message) in [
        (
            "/budget/new",
            json!({"budget_id":id,"max_budget":"wrong"}),
            StatusCode::CONFLICT,
            "record changed or already exists",
        ),
        (
            "/budget/update",
            json!({"budget_id":"missing","max_budget":"wrong"}),
            StatusCode::NOT_FOUND,
            "record not found",
        ),
        (
            "/budget/update",
            json!({"budget_id":id,"max_budget":"wrong"}),
            StatusCode::BAD_REQUEST,
            "invalid record",
        ),
        (
            "/budget/update",
            json!({"budget_id":id,"unknown":1}),
            StatusCode::BAD_REQUEST,
            "invalid record field",
        ),
        (
            "/team/new",
            json!({"team_id":null}),
            StatusCode::BAD_REQUEST,
            "invalid identifier",
        ),
    ] {
        let (actual, _, body) = app.request("POST", path, &admin, input).await;
        assert_eq!(actual, status);
        assert_eq!(body["error"]["message"], message);
    }
}

#[tokio::test]
async fn directory_membership_aliases_and_delete_batches_preserve_compatibility() {
    let app = App::new().await;
    let admin = headers(ADMIN);
    app.post("/team/new", json!({"team_id":"engineering"}))
        .await;
    app.post("/user/new", json!({"user_id":"alice"})).await;
    let team = app
        .post(
            "/team/member_add",
            json!({"team_id":"engineering","user_id":"alice","member":{"role":"admin"}}),
        )
        .await;
    assert_eq!(team["members_with_roles"][0]["role"], "team_admin");
    let team = app
        .post(
            "/team/member_update",
            json!({"team_id":"engineering","member":{"user_id":"alice","role":"user"}}),
        )
        .await;
    assert_eq!(team["members_with_roles"][0]["role"], "member");
    let (status, _, _) = app
        .request(
            "POST",
            "/team/member_update",
            &admin,
            json!({"team_id":"missing","member":{"user_id":"alice","role":"bad"}}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let team = app
        .post(
            "/team/member_delete",
            json!({"team_id":"engineering","member":{"user_id":"alice","role":"unused"}}),
        )
        .await;
    assert_eq!(team["members_with_roles"], json!([]));
    let (status, _, _) = app
        .request(
            "POST",
            "/team/delete",
            &admin,
            json!({"team_ids":["engineering","missing"]}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.store
            .get("teams", "engineering")
            .await
            .unwrap()
            .unwrap()
            .data["blocked"],
        false
    );
    let result = app
        .post(
            "/team/delete",
            json!({"team_ids":"ignored","team_id":"engineering"}),
        )
        .await;
    assert_eq!(result, json!({"deleted":["engineering"]}));
}
