use std::collections::VecDeque;
use std::sync::Mutex;

use bochi_ai_wire_meta::{ErrorResponse, RecordDeleteParams, RecordListParams, ResponsableData};
use serde::{Deserialize, Serialize};

use crate::{
    ApiClient, ApiClientError, ApiFailure, ApiRequest, ApiResponse, FieldErrors, Method, Transport,
    segment,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SampleDto {
    id: String,
    active: bool,
}
impl ResponsableData for SampleDto {}

#[derive(Debug, Eq, PartialEq)]
struct RecordedFailure {
    method: Method,
    url: String,
    kind: &'static str,
    status: Option<u16>,
    body: Option<String>,
}

#[derive(Debug, Default)]
struct MockTransport {
    responses: Mutex<VecDeque<Result<ApiResponse, ApiClientError>>>,
    requests: Mutex<Vec<ApiRequest>>,
    failures: Mutex<Vec<RecordedFailure>>,
}

impl MockTransport {
    fn with_response(response: Result<ApiResponse, ApiClientError>) -> Self {
        let mut queue = VecDeque::new();
        queue.push_back(response);
        Self {
            responses: Mutex::new(queue),
            requests: Mutex::new(Vec::new()),
            failures: Mutex::new(Vec::new()),
        }
    }

    fn ok_json<T: Serialize>(value: &T) -> Self {
        let body = serde_json::to_string(value).expect("serialize sample");
        Self::with_response(Ok(ApiResponse {
            status: 200,
            body,
            headers: Vec::new(),
        }))
    }

    fn take_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(&mut *self.requests.lock().expect("requests lock"))
    }

    fn take_failures(&self) -> Vec<RecordedFailure> {
        std::mem::take(&mut *self.failures.lock().expect("failures lock"))
    }
}

impl Transport for MockTransport {
    fn send(
        &self,
        request: ApiRequest,
    ) -> impl Future<Output = Result<ApiResponse, ApiClientError>> {
        self.requests.lock().expect("requests lock").push(request);
        let next = self
            .responses
            .lock()
            .expect("responses lock")
            .pop_front()
            .unwrap_or(Err(ApiClientError::Network));
        std::future::ready(next)
    }

    fn report(&self, failure: &ApiFailure<'_>) {
        self.failures
            .lock()
            .expect("failures lock")
            .push(RecordedFailure {
                method: failure.method,
                url: failure.url(),
                kind: failure.kind(),
                status: failure.status,
                body: failure.body.map(str::to_owned),
            });
    }
}

#[tokio::test]
async fn typed_get_query_and_write_methods_work() {
    let dto = SampleDto {
        id: "alpha".to_owned(),
        active: true,
    };
    let client = ApiClient::new(MockTransport::ok_json(&dto));
    let params = RecordListParams {
        limit: Some(50),
        offset: 10,
        search: None,
    };
    let actual: SampleDto = client
        .get_with_params("/api/admin/records/models", &params)
        .await
        .expect("get_with_params");
    assert_eq!(actual, dto);
    let requests = client.transport_ref_for_test().take_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::Get);
    assert_eq!(requests[0].path, "/api/admin/records/models");
    assert_eq!(requests[0].query.as_deref(), Some("limit=50&offset=10"));
    assert!(client.transport_ref_for_test().take_failures().is_empty());

    let client = ApiClient::new(MockTransport::ok_json(&dto));
    let written: SampleDto = client
        .write_json(Method::Put, "/api/admin/records/models/alpha", &dto)
        .await
        .expect("write_json");
    assert_eq!(written, dto);
    let requests = client.transport_ref_for_test().take_requests();
    assert_eq!(requests[0].method, Method::Put);
    assert!(
        requests[0]
            .body
            .as_deref()
            .unwrap_or_default()
            .contains("\"alpha\"")
    );
}

#[tokio::test]
async fn bearer_and_no_content_and_streaming_paths_preserve_contract() {
    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 204,
        body: String::new(),
        headers: Vec::new(),
    })));
    client
        .post_empty("/api/auth/logout")
        .await
        .expect("204 post_empty");

    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 200,
        body: String::new(),
        headers: Vec::new(),
    })));
    assert_eq!(
        client
            .delete_with_params("/api/admin/keys/vk-1", &RecordDeleteParams { version: 2 })
            .await,
        Err(ApiClientError::Invalid)
    );

    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 204,
        body: String::new(),
        headers: Vec::new(),
    })));
    client
        .post_bearer("/api/auth/bootstrap", "boot-secret")
        .await
        .expect("post_bearer");
    let requests = client.transport_ref_for_test().take_requests();
    assert_eq!(requests[0].bearer.as_deref(), Some("boot-secret"));

    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 200,
        body: "data: [DONE]\n".to_owned(),
        headers: vec![("x-request-id".to_owned(), "req-99".to_owned())],
    })));
    let payload = serde_json::json!({"stream": true});
    let mut stream = client
        .send_stream(
            Method::Post,
            &format!("/api/admin/playground/{}", segment("claude/opus")),
            Some(&payload),
            None,
            &[("x-bochi-key-id", "vk-1")],
        )
        .await
        .expect("send_stream");
    assert_eq!(stream.header("X-Request-Id"), Some("req-99"));
    assert_eq!(
        stream.next_chunk().await.expect("chunk"),
        Some(b"data: [DONE]\n".to_vec())
    );
    assert_eq!(stream.next_chunk().await.expect("eof"), None);
    let requests = client.transport_ref_for_test().take_requests();
    assert_eq!(requests[0].path, "/api/admin/playground/claude%2Fopus");
    assert_eq!(
        requests[0].headers,
        vec![("x-bochi-key-id".to_owned(), "vk-1".to_owned())]
    );
}

#[tokio::test]
async fn error_variants_and_failure_reporting_cover_all_gateway_cases() {
    // 401 unauthorized
    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 401,
        body: serde_json::to_string(&ErrorResponse::new("sign in")).expect("json"),
        headers: Vec::new(),
    })));
    let err = client.get::<SampleDto>("/api/session").await.unwrap_err();
    assert!(err.is_unauthorized());
    assert_eq!(
        client.transport_ref_for_test().take_failures()[0].status,
        Some(401)
    );

    // 409 blocked_by -> InUse vs Conflict
    let blocked = ErrorResponse::new("referenced by pool p1").blocked_by(vec!["pool p1".into()]);
    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 409,
        body: serde_json::to_string(&blocked).expect("json"),
        headers: Vec::new(),
    })));
    assert_eq!(
        client
            .get::<SampleDto>("/api/admin/records/providers/p1")
            .await,
        Err(ApiClientError::InUse("referenced by pool p1".to_owned()))
    );

    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 409,
        body: serde_json::to_string(&ErrorResponse::new("stale version")).expect("json"),
        headers: Vec::new(),
    })));
    assert_eq!(
        client
            .get::<SampleDto>("/api/admin/records/providers/p1")
            .await,
        Err(ApiClientError::Conflict)
    );

    // 400 with machine error.code -> Coded
    let coded = ErrorResponse::new("Choose an account.").code("import_needs_account");
    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 400,
        body: serde_json::to_string(&coded).expect("json"),
        headers: Vec::new(),
    })));
    assert_eq!(
        client
            .post::<SampleDto>("/api/admin/subscriptions/import")
            .await,
        Err(ApiClientError::Coded(
            "import_needs_account".to_owned(),
            "Choose an account.".to_owned()
        ))
    );

    // 503 plain server error -> Rejected and reported once
    let client = ApiClient::new(MockTransport::with_response(Ok(ApiResponse {
        status: 503,
        body: serde_json::to_string(&ErrorResponse::new("gateway warming up")).expect("json"),
        headers: Vec::new(),
    })));
    assert_eq!(
        client.get::<SampleDto>("/api/admin/overview").await,
        Err(ApiClientError::Rejected(
            503,
            "gateway warming up".to_owned()
        ))
    );
    let failures = client.transport_ref_for_test().take_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].kind, "server");
    assert_eq!(failures[0].status, Some(503));

    // Transport failure -> Network
    let client = ApiClient::new(MockTransport::with_response(Err(ApiClientError::Network)));
    assert_eq!(
        client.get::<SampleDto>("/api/admin/overview").await,
        Err(ApiClientError::Network)
    );
    assert_eq!(
        client.transport_ref_for_test().take_failures()[0].kind,
        "transport"
    );

    // Bad path rejected before hitting transport
    let client = ApiClient::new(MockTransport::default());
    assert_eq!(
        client.get::<SampleDto>("//evil.example/api").await,
        Err(ApiClientError::Invalid)
    );
    assert!(client.transport_ref_for_test().take_requests().is_empty());

    // FieldErrors summary and conversion
    let mut fields = FieldErrors::default();
    fields.insert("key_alias", "Required");
    assert_eq!(fields.get("key_alias"), Some("Required"));
    assert_eq!(
        fields.summary().as_deref(),
        Some("Fix the highlighted field.")
    );
    assert!(matches!(
        fields.into_result(),
        Err(ApiClientError::Fields(_))
    ));
}
