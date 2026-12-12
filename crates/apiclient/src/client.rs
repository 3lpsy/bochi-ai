use bochi_ai_wire_meta::{RequestableData, RequestableParams, ResponsableData};
use serde::Serialize;

use crate::failure::Sent;
use crate::http::validate_path;
use crate::{ApiClientError, ApiRequest, ApiResponse, ApiStream, HttpTransport, Method, Transport};

/// Typed client of one `bochi-ai` gateway over a pluggable [`Transport`].
#[derive(Clone, Debug)]
pub struct ApiClient<T = HttpTransport> {
    transport: T,
}

impl<T: Transport> ApiClient<T> {
    #[must_use]
    pub const fn new(transport: T) -> Self {
        Self { transport }
    }

    #[cfg(test)]
    pub(crate) const fn transport_ref_for_test(&self) -> &T {
        &self.transport
    }

    /// Sends a GET request and decodes the typed response body.
    pub async fn get<R: ResponsableData>(&self, path: &str) -> Result<R, ApiClientError> {
        self.json(request_from_path(Method::Get, path)?).await
    }

    /// Sends a GET request with URL query parameters and decodes the typed response body.
    pub async fn get_with_params<R: ResponsableData, P: RequestableParams>(
        &self,
        path: &str,
        params: &P,
    ) -> Result<R, ApiClientError> {
        let request = with_params(request_from_path(Method::Get, path)?, params)?;
        self.json(request).await
    }

    /// Sends an empty POST request and decodes the typed response body.
    pub async fn post<R: ResponsableData>(&self, path: &str) -> Result<R, ApiClientError> {
        self.json(request_from_path(Method::Post, path)?).await
    }

    /// Sends a JSON body with `method` and decodes the typed response body.
    pub async fn write_json<B: RequestableData, R: ResponsableData>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<R, ApiClientError> {
        let request = with_json_body(request_from_path(method, path)?, body)?;
        self.json(request).await
    }

    /// Sends a DELETE request with URL query parameters and decodes a JSON response body.
    pub async fn delete_json_with_params<R: ResponsableData, P: RequestableParams>(
        &self,
        path: &str,
        params: &P,
    ) -> Result<R, ApiClientError> {
        let request = with_params(request_from_path(Method::Delete, path)?, params)?;
        self.json(request).await
    }

    /// Sends a DELETE request with URL query parameters and expects HTTP 204 No Content.
    pub async fn delete_with_params<P: RequestableParams>(
        &self,
        path: &str,
        params: &P,
    ) -> Result<(), ApiClientError> {
        let request = with_params(request_from_path(Method::Delete, path)?, params)?;
        let (sent, response) = self.execute(request).await?;
        expect_no_content(&self.transport, &sent, &response)
    }

    /// Sends an empty POST request and expects HTTP 204 No Content.
    pub async fn post_empty(&self, path: &str) -> Result<(), ApiClientError> {
        let request = request_from_path(Method::Post, path)?;
        let (sent, response) = self.execute(request).await?;
        expect_no_content(&self.transport, &sent, &response)
    }

    /// Sends a POST request authenticated with a Bearer token (such as bootstrap sign-in).
    pub async fn post_bearer(&self, path: &str, token: &str) -> Result<(), ApiClientError> {
        let request = request_from_path(Method::Post, path)?.with_bearer(token);
        self.execute(request).await.map(|_| ())
    }

    /// Sends a request with optional JSON body, bearer token, and custom headers.
    pub async fn send_raw<B: Serialize + ?Sized>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
        token: Option<&str>,
        headers: &[(&str, &str)],
    ) -> Result<ApiResponse, ApiClientError> {
        let request = build_raw(method, path, body, token, headers)?;
        self.execute(request).await.map(|(_, response)| response)
    }

    /// Sends a request whose 2xx body may stream incrementally, checking non-2xx statuses first.
    pub async fn send_stream<B: Serialize + ?Sized>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
        token: Option<&str>,
        headers: &[(&str, &str)],
    ) -> Result<ApiStream, ApiClientError> {
        let request = build_raw(method, path, body, token, headers)?;
        let sent = Sent::of(&request);
        let stream = match self.transport.send_stream(request).await {
            Ok(stream) => stream,
            Err(error) => return Err(self.failed(&sent, None, error, None)),
        };
        let status = stream.status();
        if (200..300).contains(&status) {
            return Ok(stream);
        }
        let body = stream.text().await.unwrap_or_default();
        let error = ApiClientError::from_response(status, &body);
        Err(self.failed(&sent, Some(status), error, Some(&body)))
    }

    async fn json<R: ResponsableData>(&self, request: ApiRequest) -> Result<R, ApiClientError> {
        let (sent, response) = self.execute(request).await?;
        serde_json::from_str(&response.body).map_err(|_| {
            self.failed(
                &sent,
                Some(response.status),
                ApiClientError::Invalid,
                Some(&response.body),
            )
        })
    }

    async fn execute(&self, request: ApiRequest) -> Result<(Sent, ApiResponse), ApiClientError> {
        let sent = Sent::of(&request);
        let response = match self.transport.send(request).await {
            Ok(response) => response,
            Err(error) => return Err(self.failed(&sent, None, error, None)),
        };
        if (200..300).contains(&response.status) {
            return Ok((sent, response));
        }
        let error = ApiClientError::from_response(response.status, &response.body);
        Err(self.failed(&sent, Some(response.status), error, Some(&response.body)))
    }

    fn failed(
        &self,
        sent: &Sent,
        status: Option<u16>,
        error: ApiClientError,
        body: Option<&str>,
    ) -> ApiClientError {
        self.transport.report(&sent.failure(status, &error, body));
        error
    }
}

fn expect_no_content<T: Transport>(
    transport: &T,
    sent: &Sent,
    response: &ApiResponse,
) -> Result<(), ApiClientError> {
    if response.status == 204 {
        Ok(())
    } else {
        let error = ApiClientError::Invalid;
        transport.report(&sent.failure(Some(response.status), &error, Some(&response.body)));
        Err(error)
    }
}

fn request_from_path(method: Method, path: &str) -> Result<ApiRequest, ApiClientError> {
    let (base, query) = match path.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (path, None),
    };
    validate_path(base)?;
    let mut request = ApiRequest::new(method, base);
    if let Some(query) = query {
        request = request.with_query(query);
    }
    Ok(request)
}

fn with_params<P: Serialize>(
    mut request: ApiRequest,
    params: &P,
) -> Result<ApiRequest, ApiClientError> {
    let encoded = serde_urlencoded::to_string(params).map_err(|_| ApiClientError::Invalid)?;
    if !encoded.is_empty() {
        let query = match request.query.take() {
            Some(existing) if !existing.is_empty() => format!("{existing}&{encoded}"),
            _ => encoded,
        };
        request = request.with_query(query);
    }
    Ok(request)
}

fn with_json_body<B: Serialize + ?Sized>(
    request: ApiRequest,
    body: &B,
) -> Result<ApiRequest, ApiClientError> {
    let serialized = serde_json::to_string(body).map_err(|_| ApiClientError::Invalid)?;
    Ok(request.with_body(serialized))
}

fn build_raw<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: Option<&B>,
    token: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<ApiRequest, ApiClientError> {
    let mut request = request_from_path(method, path)?;
    if let Some(body) = body {
        request = with_json_body(request, body)?;
    }
    if let Some(token) = token {
        request = request.with_bearer(token);
    }
    for (name, value) in headers {
        request = request.with_header(*name, *value);
    }
    Ok(request)
}
