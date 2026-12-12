use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, Request},
};
use bochi_ai_access::Access;
use bochi_ai_accounting::{Ledger, Limits};
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn restart_settles_modern_and_legacy_reservations_once() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("gateway.db");
    let admin = "recovery-test-bootstrap-credential-only";
    {
        let store = RecordStore::connect(&path, &[64; 32]).await.unwrap();
        let access = Access::new(store.clone(), admin, "https://test.example").unwrap();
        let req = Request::post("/key/generate")
            .header("authorization", format!("Bearer {admin}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({"models":["chat"]}).to_string()))
            .unwrap();
        let response = bochi_ai_routes::access::routes(access.clone())
            .oneshot(req)
            .await
            .unwrap();
        let issued: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            format!("Bearer {}", issued["key"].as_str().unwrap())
                .parse()
                .unwrap(),
        );
        let key = access.authorize_key(&headers, Some("chat")).await.unwrap();
        access.reserve(&key, "chat", "modern", 37).await.unwrap();
        let ledger = Ledger::new(store.clone());
        let tx = store.begin_write().await.unwrap();
        ledger
            .reserve_in(
                &tx,
                "req_1704067200000_old",
                &key.key_id,
                &key.team_id,
                10,
                <[Limits; 2]>::default(),
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let legacy = store
            .get("reservations", "req_1704067200000_old")
            .await
            .unwrap()
            .unwrap();
        let mut old = legacy.data;
        old.as_object_mut().unwrap().remove("alias");
        old.as_object_mut().unwrap().remove("created_at");
        store
            .put("reservations", &legacy.id, old, Some(legacy.version))
            .await
            .unwrap();
    }
    let store = RecordStore::connect(&path, &[64; 32]).await.unwrap();
    let access = Access::new(store.clone(), admin, "https://test.example").unwrap();
    let gateway = Gateway::new(store.clone(), access, None, None).unwrap();
    assert_eq!(gateway.recover_interrupted().await.unwrap(), 2);
    assert_eq!(gateway.recover_interrupted().await.unwrap(), 0);
    let rows = store.list("requests").await.unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(
        |r| r.data["estimated_charge"] == true && r.data["outcome"] == "Interrupted by restart"
    ));
    assert_eq!(
        store.get("requests", "modern").await.unwrap().unwrap().data["model"],
        "chat"
    );
    assert_eq!(
        store
            .get("requests", "req_1704067200000_old")
            .await
            .unwrap()
            .unwrap()
            .data["created_at"],
        "2024-01-01T00:00:00+00:00"
    );
    let usage = store.list("usage").await.unwrap();
    assert_eq!(usage.len(), 2);
    assert!(
        usage
            .iter()
            .all(|r| r.data["requests"] == 1 && r.data["successful"] == 0)
    );
    assert_eq!(
        Ledger::new(store.clone())
            .spent("team", "default")
            .await
            .unwrap(),
        47
    );
}
