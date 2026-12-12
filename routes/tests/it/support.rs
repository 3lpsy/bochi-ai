use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode},
};
use bochi_ai_access::Access;
use bochi_ai_record_store::RecordStore;
use bochi_ai_routes::access::routes;
use serde_json::{Value, json};
use tower::ServiceExt;

pub const ADMIN: &str = "bootstrap-secret-for-an-isolated-test";
pub struct App {
    pub access: Access,
    pub router: Router,
    pub store: RecordStore,
    _dir: tempfile::TempDir,
}
impl App {
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&dir.path().join("gateway.db"), &[3; 32])
            .await
            .unwrap();
        let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
        Self {
            router: routes(access.clone()),
            store,
            access,
            _dir: dir,
        }
    }
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &HeaderMap,
        body: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        request.headers_mut().unwrap().extend(headers.clone());
        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, 1024 * 1024).await.unwrap();
        (
            parts.status,
            parts.headers,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
    pub async fn post(&self, path: &str, data: Value) -> Value {
        let (status, _, result) = self.request("POST", path, &headers(ADMIN), data).await;
        assert_eq!(status, StatusCode::OK, "{path} {result}");
        result
    }
    pub async fn mint(&self) -> Value {
        self.post(
            "/key/generate",
            json!({"models":["model-a"],"max_budget":0.01}),
        )
        .await
    }
}
pub fn headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {token}").parse().unwrap());
    headers
}
