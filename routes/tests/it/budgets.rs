use super::support::{ADMIN, App, headers};
use bochi_ai_access::AccessError;
use serde_json::json;

#[tokio::test]
async fn concurrent_holds_and_repeated_settlement_preserve_the_cap() {
    let app = App::new().await;
    app.post(
        "/team/new",
        json!({"team_id":"staff","models":["model-a","model-b"],"max_budget":0.01}),
    )
    .await;
    let key = app
        .post(
            "/key/generate",
            json!({"team_id":"staff","models":["model-a","model-c"]}),
        )
        .await;
    let h = headers(key["key"].as_str().unwrap());
    assert!(app.access.authorize_key(&h, Some("model-c")).await.is_err());
    let principal = app.access.authorize_key(&h, Some("model-a")).await.unwrap();
    let (a, b) = tokio::join!(
        app.access
            .reserve(&principal, "model-a", "dispatch-a", 7000),
        app.access
            .reserve(&principal, "model-a", "dispatch-b", 7000)
    );
    assert!(matches!(
        (&a, &b),
        (Ok(()), Err(AccessError::Budget)) | (Err(AccessError::Budget), Ok(()))
    ));
    let id = if a.is_ok() {
        "dispatch-a"
    } else {
        "dispatch-b"
    };
    app.access.settle(id, 2000).await.unwrap();
    app.access.settle(id, 2000).await.unwrap();
    assert!(app.access.settle(id, 1000).await.is_err());
    app.access
        .reserve(&principal, "model-a", "next", 8000)
        .await
        .unwrap();
    let (_, _, info) = app
        .request(
            "GET",
            &format!("/key/info?key={}", key["token"].as_str().unwrap()),
            &headers(ADMIN),
            json!(null),
        )
        .await;
    assert_eq!(info["info"]["spend"], 0.002);
}
#[tokio::test]
async fn rotation_and_revocation_invalidate_in_flight_credentials_before_dispatch() {
    let app = App::new().await;
    let key = app.mint().await;
    let old = key["key"].as_str().unwrap();
    let pre = app
        .access
        .authorize_key(&headers(old), Some("model-a"))
        .await
        .unwrap();
    let rotated = app.post("/key/rotate", json!({"key":key["id"]})).await;
    assert_ne!(rotated["key"], key["key"]);
    assert!(app.access.authorize_key(&headers(old), None).await.is_err());
    assert!(
        app.access
            .reserve(&pre, "model-a", "lost-grant", 0)
            .await
            .is_err()
    );
    let new = app
        .access
        .authorize_key(&headers(rotated["key"].as_str().unwrap()), None)
        .await
        .unwrap();
    assert_eq!(new.key_id, pre.key_id);
    app.post("/key/delete", json!({"keys":[key["id"]]})).await;
    let (_, _, archived) = app
        .request(
            "GET",
            &format!("/key/info?key={}", rotated["token"].as_str().unwrap()),
            &headers(ADMIN),
            json!(null),
        )
        .await;
    assert_eq!(archived["info"]["status"], "revoked");
    assert!(archived["info"]["created_at"].is_string());
    assert!(
        app.access
            .reserve(&new, "model-a", "revoked", 0)
            .await
            .is_err()
    );
    assert!(
        app.store
            .get("reservations", "revoked")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn spend_queries_and_key_info_are_bound_to_the_named_credential() {
    let app = App::new().await;
    let my_key = app.mint().await;
    let other = app.mint().await;
    for (id, key) in [("my-request", &my_key), ("other-request", &other)] {
        app.store.put("requests",id,json!({"key":key["id"],"team":"default","model":"model-a","spend_micros":15,"session_id":"coding","input_tokens":4,"output_tokens":2,"created_at":"2026-01-01T00:00:00Z"}),None).await.unwrap();
    }
    let h = headers(my_key["key"].as_str().unwrap());
    let (_, _, logs) = app.request("GET", "/spend/logs/v2", &h, json!(null)).await;
    assert_eq!(logs["total"], 1);
    assert_eq!(logs["data"][0]["request_id"], "my-request");
    assert_eq!(logs["data"][0]["total_tokens"], 6);
    let (_, _, wrong) = app
        .request("GET", "/spend/logs/v2?session_id=another", &h, json!(null))
        .await;
    assert_eq!(wrong["total"], 0);
    let (_, _, right) = app
        .request("GET", "/spend/logs/v2?session_id=coding", &h, json!(null))
        .await;
    assert_eq!(right["data"][0]["session_id"], "coding");
    let (status, _, _) = app
        .request(
            "GET",
            &format!("/key/info?key={}", other["token"].as_str().unwrap()),
            &h,
            json!(null),
        )
        .await;
    assert_eq!(status, axum::http::StatusCode::FORBIDDEN);
    let (status, _, info) = app.request("GET", "/key/info", &h, json!(null)).await;
    assert!(status.is_success());
    assert_eq!(info["info"]["id"], my_key["id"]);
}

#[tokio::test]
async fn linked_soft_budget_records_one_alert_for_settled_spend_and_keeps_serving() {
    let app = App::new().await;
    app.post(
        "/budget/new",
        json!({"budget_id":"advisory","soft_budget":0.002,"max_budget":0.005}),
    )
    .await;
    app.post(
        "/team/new",
        json!({"team_id":"ops","models":["model-a"],"budget_id":"advisory"}),
    )
    .await;
    let key = app
        .post(
            "/key/generate",
            json!({"team_id":"ops","models":["model-a"]}),
        )
        .await;
    let principal = app
        .access
        .authorize_key(&headers(key["key"].as_str().unwrap()), None)
        .await
        .unwrap();
    for (request, actual) in [("first", 1500), ("crossing", 500), ("above", 1000)] {
        app.access
            .reserve(&principal, "model-a", request, 2000)
            .await
            .unwrap();
        assert_eq!(
            app.store.list("budget_alerts").await.unwrap().len(),
            usize::from(request == "above")
        );
        app.access.settle(request, actual).await.unwrap();
    }
    let alerts = app.store.list("budget_alerts").await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].data["scope_id"], "ops");
    assert_eq!(
        alerts[0].data["budget_id"], "advisory",
        "the alert names its budget"
    );
    assert_eq!(alerts[0].data["threshold_micros"], 2000);
    assert_eq!(alerts[0].data["spent_micros"], 2000);
    assert!(matches!(
        app.access
            .reserve(&principal, "model-a", "over-cap", 2001)
            .await,
        Err(AccessError::Budget)
    ));
}

#[tokio::test]
async fn budget_preview_counts_open_holds_without_reserving_and_null_detaches_limits() {
    let app = App::new().await;
    app.post(
        "/budget/new",
        json!({"budget_id":"weekly","max_budget":0.01}),
    )
    .await;
    let key = app
        .post(
            "/key/generate",
            json!({"user_id":"operator","budget_id":"weekly","models":["model-a"]}),
        )
        .await;
    let principal = app
        .access
        .authorize_key(&headers(key["key"].as_str().unwrap()), None)
        .await
        .unwrap();
    app.access
        .reserve(&principal, "model-a", "in-flight", 6900)
        .await
        .unwrap();
    let path = format!(
        "/api/admin/budget-preview?key={}&estimate_micros=3200",
        principal.key_id
    );
    let (status, _, result) = app
        .request("GET", &path, &headers(ADMIN), json!(null))
        .await;
    assert!(status.is_success());
    assert_eq!(result["key_held_micros"], 6900);
    assert_eq!(result["key_limit_micros"], 10000);
    assert_eq!(result["allowed"], false);
    assert_eq!(app.store.list("reservations").await.unwrap().len(), 1);
    let edited = app
        .post(
            "/key/update",
            json!({"key":principal.key_id,"budget_id":null,"user_id":null}),
        )
        .await;
    assert!(edited["budget_id"].is_null() && edited["user_id"].is_null());
    let (_, _, result) = app
        .request("GET", &path, &headers(ADMIN), json!(null))
        .await;
    assert_eq!(result["allowed"], true);
}

#[tokio::test]
async fn moving_a_user_revokes_the_previous_teams_key_before_dispatch() {
    let app = App::new().await;
    let key = app
        .post("/key/generate", json!({"user_id":"service","models":["m"]}))
        .await;
    let bearer = headers(key["key"].as_str().unwrap());
    let principal = app.access.authorize_key(&bearer, Some("m")).await.unwrap();
    app.post("/team/new", json!({"team_id":"new-team"})).await;
    app.post(
        "/user/update",
        json!({"user_id":"service","team_id":"new-team"}),
    )
    .await;
    assert!(matches!(
        app.access.authorize_key(&bearer, None).await,
        Err(AccessError::Forbidden)
    ));
    assert!(matches!(
        app.access.reserve(&principal, "m", "work", 0).await,
        Err(AccessError::Forbidden)
    ));
}
