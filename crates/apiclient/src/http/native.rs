use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_TYPE};

use super::url::{REQUEST_HEADER, base, join, validate_path};
use crate::{ApiClientError, ApiRequest, ApiResponse, ApiStream, Method, Transport};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// HTTP through `reqwest` and rustls for native callers and tests.
#[derive(Clone, Debug)]
pub struct HttpTransport {
    http: reqwest::Client,
    base: String,
}

impl HttpTransport {
    /// Targets `base_url` (for example `http://127.0.0.1:8080`).
    pub fn new(base_url: &str) -> Result<Self, ApiClientError> {
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ApiClientError::Network)?;
        Ok(Self {
            http,
            base: base(base_url),
        })
    }

    async fn send_reqwest(
        &self,
        request: ApiRequest,
        timeout: Option<Duration>,
    ) -> Result<reqwest::Response, ApiClientError> {
        validate_path(&request.path)?;
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let mut builder = self
            .http
            .request(method, join(&self.base, &request))
            .header(REQUEST_HEADER, "1")
            .header(ACCEPT, "application/json");
        if let Some(timeout) = timeout {
            builder = builder.timeout(timeout);
        }
        if request.body.is_some() {
            builder = builder.header(CONTENT_TYPE, "application/json");
        }
        if let Some(token) = request.bearer {
            builder = builder.bearer_auth(token);
        }
        for (name, value) in request.headers {
            builder = builder.header(name, value);
        }
        if let Some(body) = request.body {
            builder = builder.body(body);
        }
        builder.send().await.map_err(|_| ApiClientError::Network)
    }
}

impl Transport for HttpTransport {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, ApiClientError> {
        let response = self.send_reqwest(request, Some(REQUEST_TIMEOUT)).await?;
        let status = response.status().as_u16();
        let headers = extract_headers(response.headers());
        let body = response.text().await.map_err(|_| ApiClientError::Network)?;
        Ok(ApiResponse {
            status,
            body,
            headers,
        })
    }

    async fn send_stream(&self, request: ApiRequest) -> Result<ApiStream, ApiClientError> {
        let response = self.send_reqwest(request, None).await?;
        let status = response.status().as_u16();
        let headers = extract_headers(response.headers());
        if !(200..300).contains(&status) {
            let body = response.text().await.map_err(|_| ApiClientError::Network)?;
            return Ok(ApiStream::buffered(status, headers, body.into_bytes()));
        }
        let stream = response.bytes_stream().map(|chunk| {
            chunk
                .map(|b| b.to_vec())
                .map_err(|_| ApiClientError::Network)
        });
        Ok(ApiStream::from_native_stream(status, headers, stream))
    }
}

fn extract_headers(headers: &reqwest::header::HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|v| (name.as_str().to_owned(), v.to_owned()))
        })
        .collect()
}
