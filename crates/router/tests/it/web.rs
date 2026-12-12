use super::model_gateway::{ADMIN, send};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::Value;
use tower::ServiceExt;

#[tokio::test]
async fn console_routes_with_dotted_ids_get_the_app_and_bundle_files_stay_files() {
    let dir = tempfile::tempdir().unwrap();
    let web = dir.path().join("web");
    std::fs::create_dir_all(web.join("fonts")).unwrap();
    std::fs::write(web.join("index.html"), "<main>console</main>").unwrap();
    std::fs::write(web.join("kit.css"), "body{}").unwrap();
    std::fs::write(web.join("fonts/inter.woff2"), "font").unwrap();
    let store = RecordStore::connect(&dir.path().join("records"), &[8; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(store, access, gateway, web, None, Default::default());
    let legacy = app
        .clone()
        .oneshot(
            Request::get("/playground?model=demo&key=example-id")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(legacy.status(), StatusCode::SEE_OTHER);
    assert_eq!(legacy.headers()["location"], "/playground?model=demo");
    assert_eq!(legacy.headers()["cache-control"], "no-store");
    assert_eq!(legacy.headers()["referrer-policy"], "no-referrer");
    for path in [
        "/models/qwen3.8-27b",
        "/models/qwen3.8-27b/edit",
        "/keys/new",
        "/teams",
    ] {
        let (status, body) = send(&app, "GET", path, "", Value::Null).await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "<main>console</main>"),
            "{path}"
        );
    }
    assert_eq!(
        send(&app, "GET", "/kit.css", "", Value::Null).await.1,
        "body{}"
    );
    assert_eq!(
        send(&app, "GET", "/fonts/inter.woff2", "", Value::Null)
            .await
            .1,
        "font"
    );
    let (status, _) = send(&app, "GET", "/api/admin/unknown.json", "", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
