use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    middleware,
};
use bochi_ai_access::Access;
use bochi_ai_record_store::RecordStore;
use bochi_ai_routes::subscriptions::routes;
use bochi_ai_subscriptions::{note_failure, resolve, validate_links, validate_record};
use serde_json::{Value, json};
use tower::ServiceExt;

const ADMIN: &str = "invented-bootstrap-token-for-tests-only";
struct Portal {
    router: Router,
    store: RecordStore,
    _dir: tempfile::TempDir,
}
impl Portal {
    async fn new() -> Self {
        let d = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&d.path().join("gateway.db"), &[42; 32])
            .await
            .unwrap();
        let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
        let router = routes(store.clone()).layer(middleware::from_fn_with_state(
            access,
            bochi_ai_extractors::require_admin,
        ));
        for (kind, id, v) in [
            ("providers", "up", json!({"kind":"codex"})),
            (
                "subscriptions",
                "one",
                json!({"provider":"up","plan":"pro"}),
            ),
            (
                "pools",
                "pool",
                json!({"provider":"up","plan":"pro","members":[{"account":"one"}],"stale":"last_resort"}),
            ),
        ] {
            validate_links(&store, kind, &v).await.unwrap();
            store.put(kind, id, v, None).await.unwrap();
        }
        Self {
            router,
            store,
            _dir: d,
        }
    }
    async fn call(&self, path: &str, body: Option<Value>, auth: bool) -> (StatusCode, String) {
        let mut b = Request::builder()
            .method(if body.is_some() { "POST" } else { "GET" })
            .uri(path)
            .header("content-type", "application/json");
        if auth {
            b = b.header("authorization", format!("Bearer {ADMIN}"));
        }
        let res = self
            .router
            .clone()
            .oneshot(
                b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = res.status();
        let text = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (status, String::from_utf8(text.to_vec()).unwrap())
    }
}
#[tokio::test]
async fn administrator_import_binds_secret_to_provider_and_account_incarnations() {
    let app = Portal::new().await;
    let body = json!({"kind":"codex","into":{"account":"one"},"credential":{"tokens":{"access_token":"upstream-sensitive-token","account_id":"acct"}}});
    assert_eq!(
        app.call("/api/admin/subscriptions/import", Some(body.clone()), false)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert!(
        matches!(resolve(&app.store,"pool","test",None).await,Err(bochi_ai_subscriptions::SubscriptionError::Exhausted(reasons)) if reasons.iter().any(|reason| reason.contains("one: sign-in required")))
    );
    assert_eq!(
        app.call("/api/admin/subscriptions/import", Some(body), true)
            .await
            .0,
        StatusCode::OK
    );
    let d = resolve(&app.store, "pool", "test", None).await.unwrap();
    assert_eq!(
        (d.account.as_str(), d.token.as_deref()),
        ("one", Some("upstream-sensitive-token"))
    );
    let (s, v) = app
        .call("/api/admin/subscriptions/status", None, true)
        .await;
    assert_eq!(s, StatusCode::OK);
    assert!(!v.contains("upstream-sensitive-token"));
    let secret = app.store.list("sub_secret").await.unwrap();
    assert!(
        !secret[0]
            .data
            .to_string()
            .contains("upstream-sensitive-token")
    );
    note_failure(&app.store, &d, 429, Some(120)).await.unwrap();
    let (_, preview) = app.call("/api/admin/pools/pool/preview", None, true).await;
    assert!(preview.contains("cooling down"));
    let imported = json!({"kind":"codex","into":{"account":"one"},"credential":{"tokens":{"access_token":"replacement","account_id":"acct"}}});
    assert_eq!(
        app.call("/api/admin/subscriptions/import", Some(imported), true)
            .await
            .0,
        StatusCode::OK
    );
    note_failure(&app.store, &d, 401, None).await.unwrap();
    let current = resolve(&app.store, "pool", "test", None).await.unwrap();
    assert_eq!(current.token.as_deref(), Some("replacement"));
    let p = app.store.get("providers", "up").await.unwrap().unwrap();
    app.store
        .put("providers", "up", json!({"kind":"claude"}), Some(p.version))
        .await
        .unwrap();
    assert!(resolve(&app.store, "pool", "test", None).await.is_err());
    assert!(
        app.call("/api/admin/subscriptions/status", None, true)
            .await
            .1
            .contains("\"has_credential\":false")
    );
    let a = app
        .store
        .get("subscriptions", "one")
        .await
        .unwrap()
        .unwrap();
    app.store
        .delete("subscriptions", "one", a.version)
        .await
        .unwrap();
    app.store
        .put("subscriptions", "one", a.data, None)
        .await
        .unwrap();
    assert!(
        app.call("/api/admin/subscriptions/status", None, true)
            .await
            .1
            .contains("\"has_credential\":false")
    );
}

#[test]
fn provider_tokens_are_confined_to_the_registered_https_origin() {
    for url in [
        "https://wrong.example/v1",
        "https://user:secret@chatgpt.com/backend-api/codex",
        "http://chatgpt.com/backend-api/codex",
    ] {
        assert!(validate_record("providers", &json!({"kind":"codex","base_url":url})).is_err());
    }
    assert!(
        validate_record(
            "providers",
            &json!({"kind":"codex","token_url":"https://other.example/token"})
        )
        .is_err()
    );
    assert!(
        validate_record(
            "providers",
            &json!({"kind":"codex","redirect_uri":"http://remote.example/callback"})
        )
        .is_err()
    );
}

#[tokio::test]
async fn readonly_pool_selection_can_finish_while_an_accounting_writer_is_active() {
    use std::time::Duration;
    use tokio::time::timeout;

    let app = Portal::new().await;
    let imported = json!({"kind":"codex","into":{"account":"one"},"credential":{"tokens":{"access_token":"imported-access","account_id":"test"}}});
    assert_eq!(
        app.call("/api/admin/subscriptions/import", Some(imported), true)
            .await
            .0,
        StatusCode::OK
    );
    let mut pool = app.store.get("pools", "pool").await.unwrap().unwrap();
    pool.data["strategy"] = json!("weighted_round_robin");
    app.store
        .put("pools", "weighted", pool.data, None)
        .await
        .unwrap();
    let writer = app.store.begin_write().await.unwrap();
    let response = timeout(
        Duration::from_secs(2),
        app.call("/api/admin/pools/weighted/preview", None, true),
    )
    .await
    .expect("pool preview waited for the SQLite writer");
    assert_eq!(response.0, StatusCode::OK, "{}", response.1);
    let destination = timeout(
        Duration::from_secs(2),
        resolve(&app.store, "pool:pool", "test", None),
    )
    .await
    .expect("stateless pool selection waited for the SQLite writer")
    .unwrap();
    assert_eq!(destination.account, "one");
    writer.rollback().await.unwrap();
}

#[tokio::test]
async fn legacy_and_explicit_pool_targets_carry_the_same_fallback_snapshot() {
    let app = Portal::new().await;
    let imported = json!({"kind":"codex","into":{"account":"one"},"credential":{"tokens":{"access_token":"fixture","account_id":"acct"}}});
    assert_eq!(
        app.call("/api/admin/subscriptions/import", Some(imported), true)
            .await
            .0,
        StatusCode::OK
    );
    let provider = json!({"kind":"compatible","base_url":"https://fixture.example/v1","auth":"bearer","metered":true});
    app.store
        .put("providers", "paid", provider, None)
        .await
        .unwrap();
    bochi_ai_subscriptions::set_provider_token(&app.store, "paid", "fixture-paid-provider-token")
        .await
        .unwrap();
    let mut pool = app.store.get("pools", "pool").await.unwrap().unwrap();
    pool.data["fallback"] = json!("paid");
    app.store
        .put("pools", "pool", pool.data, Some(pool.version))
        .await
        .unwrap();
    for target in ["pool", "pool:pool"] {
        let dst = resolve(&app.store, target, "test", None).await.unwrap();
        assert_eq!(dst.account, "one");
        assert_eq!(dst.fallback.as_deref(), Some("paid"));
        assert!(!dst.is_metered_fallback());
    }
    let subscribed = resolve(&app.store, "pool", "test", None).await.unwrap();
    note_failure(&app.store, &subscribed, 429, Some(120))
        .await
        .unwrap();
    let fallback = resolve(&app.store, "pool", "test", None).await.unwrap();
    assert!(fallback.is_metered_fallback());
    let direct = resolve(&app.store, "provider:paid", "test", None)
        .await
        .unwrap();
    assert!(direct.metered);
    assert!(!direct.is_metered_fallback());
}
