use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ReadableStreamDefaultReader, Request, RequestCredentials, RequestInit, Response};

use super::url::{REQUEST_HEADER, base, join, validate_path};
use crate::{ApiClientError, ApiRequest, ApiResponse, ApiStream, Transport};

#[wasm_bindgen]
extern "C" {
    type AbortController;

    #[wasm_bindgen(constructor, catch)]
    fn new() -> Result<AbortController, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn signal(this: &AbortController) -> JsValue;

    #[wasm_bindgen(method)]
    fn abort(this: &AbortController);
}

/// Aborts an in-flight browser fetch if its future is cancelled before completion.
struct AbortGuard {
    controller: Option<AbortController>,
}

impl AbortGuard {
    fn new() -> Self {
        Self {
            controller: AbortController::new().ok(),
        }
    }

    fn attach(&self, init: &RequestInit) {
        if let Some(controller) = &self.controller {
            let _ = js_sys::Reflect::set(
                init.as_ref(),
                &JsValue::from_str("signal"),
                &controller.signal(),
            );
        }
    }

    fn disarm(&mut self) {
        self.controller = None;
    }
}

impl Drop for AbortGuard {
    fn drop(&mut self) {
        if let Some(controller) = self.controller.take() {
            controller.abort();
        }
    }
}

/// Same-origin or explicit-origin HTTP through the browser's `fetch`.
#[derive(Clone, Debug)]
pub struct HttpTransport {
    base: String,
}

impl HttpTransport {
    /// Targets an explicit origin; returns `Result` to match the native constructor.
    pub fn new(base_url: &str) -> Result<Self, ApiClientError> {
        Ok(Self {
            base: base(base_url),
        })
    }

    /// Calls the page's own origin; cookies ride along via `credentials: same-origin`.
    #[must_use]
    pub const fn same_origin() -> Self {
        Self {
            base: String::new(),
        }
    }

    async fn fetch_response(
        &self,
        request: &ApiRequest,
        guard: &AbortGuard,
    ) -> Result<Response, ApiClientError> {
        validate_path(&request.path)?;
        let init = RequestInit::new();
        init.set_method(request.method.as_str());
        init.set_credentials(RequestCredentials::SameOrigin);
        guard.attach(&init);
        if let Some(body) = request.body.as_deref() {
            init.set_body(&JsValue::from_str(body));
        }
        let target = join(&self.base, request);
        let fetch_request =
            Request::new_with_str_and_init(&target, &init).map_err(|_| ApiClientError::Network)?;
        let headers = fetch_request.headers();
        let set = |name: &str, value: &str| {
            headers
                .set(name, value)
                .map_err(|_| ApiClientError::Invalid)
        };
        set(REQUEST_HEADER, "1")?;
        set("accept", "application/json")?;
        if request.body.is_some() {
            set("content-type", "application/json")?;
        }
        if let Some(token) = request.bearer.as_deref() {
            set("authorization", &format!("Bearer {token}"))?;
        }
        for (name, value) in &request.headers {
            set(name, value)?;
        }

        let window = web_sys::window().ok_or(ApiClientError::Network)?;
        let value = JsFuture::from(window.fetch_with_request(&fetch_request))
            .await
            .map_err(|_| ApiClientError::Network)?;
        value.dyn_into().map_err(|_| ApiClientError::Network)
    }
}

impl Transport for HttpTransport {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, ApiClientError> {
        let mut guard = AbortGuard::new();
        let response = self.fetch_response(&request, &guard).await?;
        let status = response.status();
        let headers = extract_headers(&response);
        let body = read_text(&response).await;
        guard.disarm();
        Ok(ApiResponse {
            status,
            body,
            headers,
        })
    }

    async fn send_stream(&self, request: ApiRequest) -> Result<ApiStream, ApiClientError> {
        let mut guard = AbortGuard::new();
        let response = self.fetch_response(&request, &guard).await?;
        let status = response.status();
        let headers = extract_headers(&response);
        if (200..300).contains(&status)
            && let Some(stream) = response.body()
            && let Ok(reader) = stream
                .get_reader()
                .dyn_into::<ReadableStreamDefaultReader>()
        {
            guard.disarm();
            return Ok(ApiStream::from_web_reader(status, headers, reader));
        }
        let body = read_text(&response).await;
        guard.disarm();
        Ok(ApiStream::buffered(status, headers, body.into_bytes()))
    }
}

fn extract_headers(response: &Response) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let headers = response.headers();
    for name in ["x-request-id", "content-type"] {
        if let Ok(Some(value)) = headers.get(name) {
            out.push((name.to_owned(), value));
        }
    }
    out
}

async fn read_text(response: &Response) -> String {
    match response.text() {
        Ok(promise) => JsFuture::from(promise)
            .await
            .ok()
            .and_then(|value| value.as_string())
            .unwrap_or_default(),
        Err(_) => String::new(),
    }
}
