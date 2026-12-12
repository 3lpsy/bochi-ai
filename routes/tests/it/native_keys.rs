use super::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn issuance_requires_existing_owners_and_explicit_grants() {
    let app = App::new().await;
    let base = "/api/admin/keys";
    let admin = headers(ADMIN);
    let fields = json!({"team_id":"research","models":["small"]});
    assert_eq!(
        app.request("POST", base, &HeaderMap::new(), fields.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.request("POST", base, &admin, fields.clone()).await.0,
        StatusCode::BAD_REQUEST
    );
    assert!(app.store.get("teams", "research").await.unwrap().is_none());
    app.post(
        "/team/new",
        json!({"team_id":"research","models":["small"]}),
    )
    .await;
    assert_eq!(
        app.request("POST", base, &admin, json!({"team_id":"research"}))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.request(
            "POST",
            base,
            &admin,
            json!({"team_id":"research","models":["large"]})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let mut unknown_owner = fields.clone();
    unknown_owner["user_id"] = json!("unknown");
    assert_eq!(
        app.request("POST", base, &admin, unknown_owner).await.0,
        StatusCode::FORBIDDEN
    );
    assert!(app.store.get("users", "unknown").await.unwrap().is_none());
    let (status, _, empty) = app
        .request(
            "POST",
            base,
            &admin,
            json!({"team_id":"research","models":[]}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(
        app.access
            .authorize_key(&headers(empty["secret"].as_str().unwrap()), Some("small"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn key_revisions_protect_rotation_updates_and_revocation_across_apis() {
    let app = App::new().await;
    app.post("/team/new", json!({"team_id":"ops","models":["small"]}))
        .await;
    let admin = headers(ADMIN);
    let (status,_,issued)=app.request("POST","/api/admin/keys",&admin,json!({"team_id":"ops","models":["small"],"key_alias":"nightly","max_budget_micros":430001})).await;
    assert_eq!(status, StatusCode::CREATED, "{issued}");
    assert_eq!(issued.as_object().unwrap().len(), 3);
    let id = issued["key_id"].as_str().unwrap();
    let secret = issued["secret"].as_str().unwrap();
    let path = format!("/api/admin/keys/{id}");
    let (status, _, info) = app.request("GET", &path, &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(info["data"]["key_id"], id);
    assert_eq!(info["data"]["max_budget_micros"], 430001);
    assert_eq!(info["version"], issued["version"]);
    assert!(!info.to_string().contains(secret));
    assert!(info.get("token").is_none() && info.get("key_hash").is_none());
    for field in ["team_id", "models", "key_alias", "blocked"] {
        let edit = json!({"version":issued["version"],"data":{(field):null}});
        assert_eq!(
            app.request("PUT", &path, &admin, edit).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{field}"
        );
    }
    let (_, _, updated) = app
        .request(
            "PUT",
            &path,
            &admin,
            json!({"version":issued["version"],"data":{"max_budget_micros":null}}),
        )
        .await;
    assert_ne!(updated["version"], issued["version"]);
    let rotate = format!("{path}/rotate");
    assert_eq!(
        app.request(
            "POST",
            &rotate,
            &admin,
            json!({"version":issued["version"]})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (status, _, replacement) = app
        .request(
            "POST",
            &rotate,
            &admin,
            json!({"version":updated["version"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(replacement["version"], updated["version"]);
    assert!(
        app.access
            .authorize_key(&headers(secret), Some("small"))
            .await
            .is_err()
    );
    assert!(
        app.access
            .authorize_key(
                &headers(replacement["secret"].as_str().unwrap()),
                Some("small")
            )
            .await
            .is_ok()
    );
    let stale = format!("{path}?version={}", replacement["version"]);
    let classic = app.post("/key/rotate", json!({"key":id})).await;
    assert_eq!(classic["token"], classic["key_hash"]);
    assert_eq!(
        app.request("DELETE", &stale, &admin, Value::Null).await.0,
        StatusCode::CONFLICT
    );
    let (_, _, current) = app.request("GET", &path, &admin, Value::Null).await;
    assert!(current["data"]["max_budget_micros"].is_null());
    let (status, _, revoked) = app
        .request(
            "DELETE",
            &format!("{path}?version={}", current["version"]),
            &admin,
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(revoked["version"], current["version"]);
    assert!(
        app.access
            .authorize_key(&headers(classic["key"].as_str().unwrap()), None)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn scoped_spend_preserves_integer_amounts_and_filter_order() {
    let app = App::new().await;
    let own = app.mint().await;
    let other = app.mint().await;
    for (request, key, date) in [
        ("older", &own, "2026-01-06T01:00:00Z"),
        ("newer", &own, "2026-01-06T02:00:00Z"),
        ("unrelated", &other, "2026-01-06T02:30:00Z"),
    ] {
        app.store.put("requests",request,json!({"key":key["id"],"created_at":date,"team":"default","spend_micros":430001,"model":"small"}),None).await.unwrap();
    }
    let actor = headers(own["key"].as_str().unwrap());
    let (status, _, page) = app
        .request(
            "GET",
            "/api/spend?page=1&page_size=1&from=2026-01-06",
            &actor,
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 2);
    let row = &page["items"][0];
    assert_eq!(row["request_id"], "newer");
    assert_eq!(row["created_at"], "2026-01-06T02:00:00Z");
    assert_eq!(row["key_id"], own["id"]);
    assert_eq!(row["spend_micros"], 430001);
    assert!(row.get("api_key").is_none() && row.get("spend").is_none());
    let (_, _, second) = app
        .request("GET", "/api/spend?page=2&page_size=1", &actor, Value::Null)
        .await;
    assert_eq!(second["items"][0]["request_id"], "older");
    assert_eq!(
        app.request(
            "GET",
            &format!("/api/spend?key_id={}", other["id"].as_str().unwrap()),
            &actor,
            Value::Null
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.request("GET", "/api/spend?page_size=0", &actor, Value::Null)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let (_, _, legacy) = app
        .request("GET", "/spend/logs/v2?page_size=1", &actor, Value::Null)
        .await;
    assert_eq!(legacy["data"][0]["api_key"], own["id"]);
    assert_eq!(legacy["data"][0]["spend"], 0.430001);
}

#[tokio::test]
async fn key_list_rows_carry_status_hint_spend_cap_and_last_use() {
    let app = App::new().await;
    let admin = headers(ADMIN);
    app.post("/team/new", json!({"team_id":"ops","models":["small"]}))
        .await;
    let (status, _, _) = app
        .request(
            "POST",
            "/api/admin/budgets",
            &admin,
            json!({"id":"cap","data":{"name":"Ops monthly","max_budget_micros":1_000_000}}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let issue = |body: Value| app.request("POST", "/api/admin/keys", &admin, body);
    let (_, _, capped) = issue(json!({"team_id":"ops","models":["small"],"key_alias":"capped","budget_id":"cap","max_budget_micros":2_000_000})).await;
    let (_, _, paused) =
        issue(json!({"team_id":"ops","models":["small"],"key_alias":"paused"})).await;
    let (capped_id, paused_id) = (
        capped["key_id"].as_str().unwrap(),
        paused["key_id"].as_str().unwrap(),
    );
    let edit = json!({"version":paused["version"],"data":{"blocked":true}});
    let path = format!("/api/admin/keys/{paused_id}");
    assert_eq!(
        app.request("PUT", &path, &admin, edit).await.0,
        StatusCode::OK
    );
    let tx = app.store.begin_write().await.unwrap();
    let limits = Default::default();
    let ledger = app.access.ledger();
    ledger
        .reserve_in(&tx, "req-1", capped_id, "ops", 0, limits)
        .await
        .unwrap();
    ledger.settle_in(&tx, "req-1", 250_000).await.unwrap();
    tx.commit().await.unwrap();
    app.store
        .put(
            "requests",
            "req-1",
            json!({"key":capped_id,"team":"ops","created_at":"2026-01-06T02:00:00Z"}),
            None,
        )
        .await
        .unwrap();

    let (status, _, page) = app
        .request("GET", "/api/admin/keys", &admin, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let rows = page["items"].as_array().unwrap();
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap()["data"].clone();
    let (capped_row, paused_row) = (row(capped_id), row(paused_id));
    let secret = capped["secret"].as_str().unwrap();
    assert_eq!(capped_row["status"], "active");
    assert_eq!(
        capped_row["secret_hint"],
        format!("sk-…{}", &secret[secret.len() - 4..])
    );
    assert_eq!(capped_row["spend_micros"], 250_000);
    assert_eq!(capped_row["budget_limit_micros"], 1_000_000);
    assert_eq!(capped_row["last_used_at"], "2026-01-06T02:00:00Z");
    assert_eq!(paused_row["status"], "disabled");
    assert_eq!(paused_row["spend_micros"], 0);
    assert!(paused_row["last_used_at"].is_null() && paused_row["budget_limit_micros"].is_null());
    assert!(!page.to_string().contains(secret));

    for (filter, expected) in [("disabled", paused_id), ("active", capped_id)] {
        let query = format!("/api/admin/keys?status={filter}&team_id=ops");
        let (_, _, page) = app.request("GET", &query, &admin, Value::Null).await;
        assert_eq!(page["total"], 1, "{filter}");
        assert_eq!(page["items"][0]["id"], expected);
    }
    for query in [
        "/api/admin/keys?status=blocked",
        "/api/admin/keys?team_id=a%20b",
    ] {
        assert_eq!(
            app.request("GET", query, &admin, Value::Null).await.0,
            StatusCode::BAD_REQUEST,
            "{query}"
        );
    }
    let info_path = format!("/key/info?key={paused_id}");
    let (_, _, info) = app.request("GET", &info_path, &admin, Value::Null).await;
    assert_eq!(info["info"]["status"], "disabled");
}
