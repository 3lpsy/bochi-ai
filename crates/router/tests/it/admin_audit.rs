use super::model_gateway::{ADMIN, ok, send};
use axum::http::StatusCode;
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};

#[tokio::test]
async fn audit_follows_committed_revisions_and_denies_non_admin_readers() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("db"), &[19; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store,
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    );
    let path = "/api/admin/records/providers";
    let body = json!({"id":"local","data":{"kind":"compatible","base_url":"https://private.example","auth":"bearer"}});
    let created = ok(&app, "POST", path, ADMIN, body.clone()).await;
    assert_eq!(
        send(&app, "POST", path, ADMIN, body).await.0,
        StatusCode::CONFLICT
    );
    let endpoint = "/api/admin/audit";
    assert_eq!(
        send(&app, "GET", endpoint, "ordinary-key", Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let page = ok(
        &app,
        "GET",
        &format!("{endpoint}?limit=2"),
        ADMIN,
        Value::Null,
    )
    .await;
    let events = page["items"].as_array().unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(page["total"], 5);
    assert_eq!(events[0]["status"], 409);
    assert_eq!(events[1]["event"], "started");
    assert_eq!(events[0]["operation_id"], events[1]["operation_id"]);
    let rest = ok(
        &app,
        "GET",
        &format!("{endpoint}?before={}", page["next_cursor"]),
        ADMIN,
        Value::Null,
    )
    .await;
    let events = rest["items"].as_array().unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[1]["actor"], "bootstrap");
    assert_eq!(events[1]["event"], "created");
    assert_eq!(events[1]["route"], path);
    assert_eq!(events[1]["resource_id"], "local");
    assert_eq!(events[1]["version"], created["version"]);
    assert_eq!(events[1]["operation_id"], events[0]["operation_id"]);
    assert!(rest["next_cursor"].is_null());
    assert!(!rest.to_string().contains("private.example"));
    assert_eq!(
        send(
            &app,
            "GET",
            "/api/admin/audit?limit=101",
            ADMIN,
            Value::Null
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let credential = "fixture-provider-credential";
    ok(
        &app,
        "POST",
        "/api/admin/providers/local/credential",
        ADMIN,
        json!({"token":credential}),
    )
    .await;
    let page = ok(&app, "GET", endpoint, ADMIN, Value::Null).await;
    let credential_event = &page["items"][1];
    assert_eq!(credential_event["resource"], "providers");
    assert_eq!(credential_event["resource_id"], "local");
    assert_eq!(credential_event["event"], "credential_updated");
    assert_eq!(
        credential_event["operation_id"],
        page["items"][0]["operation_id"]
    );
    assert!(!page.to_string().contains(credential));
    let changes = ok(
        &app,
        "GET",
        &format!("{endpoint}?changes_only=true&resource=providers&actor=bootstrap"),
        ADMIN,
        Value::Null,
    )
    .await;
    let kinds = changes["items"].as_array().unwrap();
    assert_eq!(kinds.len(), 2);
    assert!(kinds.iter().all(|e| e["resource"] == "providers"));
    let nobody = format!("{endpoint}?actor=someone-else");
    assert!(
        ok(&app, "GET", &nobody, ADMIN, Value::Null).await["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        send(
            &app,
            "GET",
            &format!("{endpoint}?resource=secrets"),
            ADMIN,
            Value::Null
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let project_id = "example-project-id";
    assert_eq!(
        send(
            &app,
            "POST",
            &format!("/v1/organization/projects/{project_id}"),
            ADMIN,
            json!({"name":"project"})
        )
        .await
        .0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let page = ok(&app, "GET", endpoint, ADMIN, Value::Null).await;
    assert_eq!(
        page["items"][0]["route"],
        "/v1/organization/projects/{project_id}"
    );
    assert!(!page.to_string().contains(project_id));
}

#[tokio::test]
async fn managed_key_audit_contains_only_the_stable_identifier_and_revision() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("db"), &[11; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store,
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    );
    ok(
        &app,
        "POST",
        "/team/new",
        ADMIN,
        json!({"team_id":"engineering","models":["small"]}),
    )
    .await;
    let id = format!("vk-{}", bochi_ai_access::generate_secret().unwrap());
    let secret = format!("sk-{}", bochi_ai_access::generate_secret().unwrap());
    let path = format!("/api/admin/keys/{id}/credential");
    let saved = ok(
        &app,
        "PUT",
        &path,
        ADMIN,
        json!({"version":0,"secret":secret,"data":{"team_id":"engineering","models":[]}}),
    )
    .await;
    let page = ok(&app, "GET", "/api/admin/audit", ADMIN, Value::Null).await;
    let event = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["resource_id"] == id)
        .unwrap();
    assert_eq!(event["actor"], "bootstrap");
    assert_eq!(event["version"], saved["version"]);
    assert_eq!(event["route"], "/api/admin/keys/{key_id}/credential");
    let audit = page.to_string();
    for private in [
        &secret,
        &bochi_ai_access::credential_digest(&secret),
        saved["credential_fingerprint"].as_str().unwrap(),
    ] {
        assert!(!audit.contains(private));
    }
}
