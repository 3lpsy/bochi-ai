use crate::{ApiClientError, ApiRequest, Method};

/// Failure metadata handed to [`crate::Transport::report`]; the reporter redacts URLs and bodies.
#[derive(Debug)]
pub struct ApiFailure<'a> {
    pub method: Method,
    pub path: &'a str,
    pub query: Option<&'a str>,
    pub status: Option<u16>,
    pub error: &'a ApiClientError,
    /// Raw response body when the server answered.
    pub body: Option<&'a str>,
}

impl ApiFailure<'_> {
    /// Path with the query string it was sent with.
    #[must_use]
    pub fn url(&self) -> String {
        match self.query {
            Some(query) if !query.is_empty() => format!("{}?{query}", self.path),
            _ => self.path.to_owned(),
        }
    }

    /// Classifies where the failure arose: `server`, `transport`, or `local`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self.error {
            ApiClientError::Unauthorized
            | ApiClientError::Forbidden
            | ApiClientError::Conflict
            | ApiClientError::InUse(_)
            | ApiClientError::Rejected(_, _)
            | ApiClientError::Coded(_, _) => "server",
            ApiClientError::Network => "transport",
            ApiClientError::Invalid | ApiClientError::Fields(_) => "local",
        }
    }
}

/// Request metadata kept while the request itself moves into `Transport::send`.
pub(crate) struct Sent {
    method: Method,
    path: String,
    query: Option<String>,
}

impl Sent {
    pub(crate) fn of(request: &ApiRequest) -> Self {
        Self {
            method: request.method,
            path: request.path.clone(),
            query: request.query.clone(),
        }
    }

    pub(crate) fn failure<'a>(
        &'a self,
        status: Option<u16>,
        error: &'a ApiClientError,
        body: Option<&'a str>,
    ) -> ApiFailure<'a> {
        ApiFailure {
            method: self.method,
            path: &self.path,
            query: self.query.as_deref(),
            status: status.or_else(|| error.status()),
            error,
            body,
        }
    }
}
