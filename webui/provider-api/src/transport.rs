use bochi_ai_apiclient::{
    ApiClientError, ApiFailure, ApiRequest, ApiResponse, ApiStream, Transport,
};

use crate::expiry;

/// Same-origin browser transport with 401 session expiry and RUM error reporting.
#[derive(Clone, Debug)]
pub struct WebTransport {
    http: Http,
}

impl WebTransport {
    #[must_use]
    pub const fn same_origin() -> Self {
        Self {
            http: Http::same_origin(),
        }
    }
}

impl Transport for WebTransport {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, ApiClientError> {
        let path = request.path.clone();
        let response = self.http.send(request).await?;
        if response.status == 401 {
            handle_unauthorized(&path);
        }
        Ok(response)
    }

    async fn send_stream(&self, request: ApiRequest) -> Result<ApiStream, ApiClientError> {
        let path = request.path.clone();
        let stream = self.http.send_stream(request).await?;
        if stream.status() == 401 {
            handle_unauthorized(&path);
        }
        Ok(stream)
    }

    fn report(&self, failure: &ApiFailure<'_>) {
        match failure.error {
            ApiClientError::Network => {
                bochi_ai_webui_rum::report(
                    "transport",
                    "Could not reach the gateway",
                    &serde_json::json!({
                        "url": failure.path,
                        "http_method": failure.method.as_str(),
                    }),
                );
            }
            ApiClientError::Rejected(status, reason) => {
                bochi_ai_webui_rum::report(
                    "server",
                    reason,
                    &serde_json::json!({
                        "url": failure.path,
                        "http_method": failure.method.as_str(),
                        "http_status": failure.status.unwrap_or(*status),
                    }),
                );
            }
            ApiClientError::Coded(_, reason) => {
                bochi_ai_webui_rum::report(
                    "server",
                    reason,
                    &serde_json::json!({
                        "url": failure.path,
                        "http_method": failure.method.as_str(),
                        "http_status": failure.status.unwrap_or(400),
                    }),
                );
            }
            ApiClientError::Unauthorized
            | ApiClientError::Forbidden
            | ApiClientError::Conflict
            | ApiClientError::InUse(_)
            | ApiClientError::Invalid
            | ApiClientError::Fields(_) => {}
        }
    }
}

fn handle_unauthorized(path: &str) {
    if expiry::is_session_expiry(path) {
        bochi_ai_webui_rum::clear();
        let _ = expiry::on_unauthorized(path);
    }
}

#[cfg(target_arch = "wasm32")]
use bochi_ai_apiclient::HttpTransport as Http;

/// Host build stub so workspace clippy and pure-logic tests compile outside a browser.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
struct Http;

#[cfg(not(target_arch = "wasm32"))]
impl Http {
    const fn same_origin() -> Self {
        Self
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Transport for Http {
    fn send(
        &self,
        _request: ApiRequest,
    ) -> impl Future<Output = Result<ApiResponse, ApiClientError>> {
        std::future::ready(Err(ApiClientError::Network))
    }
}
