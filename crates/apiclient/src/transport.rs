use crate::{ApiClientError, ApiFailure, ApiRequest, ApiResponse, ApiStream};

/// Carries one request to whatever answers it: HTTP or an in-memory test double.
pub trait Transport {
    fn send(
        &self,
        request: ApiRequest,
    ) -> impl Future<Output = Result<ApiResponse, ApiClientError>>;

    /// Carries a request whose response body may be consumed incrementally (such as SSE).
    fn send_stream(
        &self,
        request: ApiRequest,
    ) -> impl Future<Output = Result<ApiStream, ApiClientError>> {
        async move {
            let response = self.send(request).await?;
            Ok(ApiStream::buffered(
                response.status,
                response.headers,
                response.body.into_bytes(),
            ))
        }
    }

    /// Hears every failed call once, after the error is known. Telemetry reports it;
    /// the default ignores it.
    fn report(&self, _failure: &ApiFailure<'_>) {}
}
