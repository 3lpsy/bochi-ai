use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bochi_ai_access::AccessError;
use bochi_ai_record_store::StoreError;
use serde_json::json;

pub enum Failure {
    Access(AccessError),
    Reject(StatusCode, &'static str),
    Store(StoreError),
}
/// What a span's line says of a failure: the fixed message, never a request's content.
impl std::fmt::Display for Failure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Access(error) => error.fmt(out),
            Self::Reject(_, message) => out.write_str(message),
            Self::Store(error) => error.fmt(out),
        }
    }
}
pub(crate) struct Rejection {
    pub error: Failure,
    pub outcome: &'static str,
}

impl Rejection {
    pub(crate) fn new(error: impl Into<Failure>, outcome: &'static str) -> Self {
        Self {
            error: error.into(),
            outcome,
        }
    }
}
impl From<Failure> for Rejection {
    fn from(error: Failure) -> Self {
        Self::new(error, "Request rejected")
    }
}
impl From<StoreError> for Rejection {
    fn from(error: StoreError) -> Self {
        Self::new(error, "Storage unavailable")
    }
}

impl From<StoreError> for Failure {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
impl From<AccessError> for Failure {
    fn from(e: AccessError) -> Self {
        Self::Access(e)
    }
}
impl Failure {
    pub fn invalid(msg: &'static str) -> Self {
        Self::Reject(StatusCode::BAD_REQUEST, msg)
    }
    pub(crate) fn status(&self) -> StatusCode {
        match self {
            Self::Access(e) => e.status(),
            Self::Store(StoreError::Conflict) => StatusCode::CONFLICT,
            Self::Store(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Reject(code, _) => *code,
        }
    }
    pub(crate) fn body(&self) -> serde_json::Value {
        let code = self.status();
        let msg = match self {
            Self::Access(e) => return e.body(),
            Self::Store(StoreError::Conflict) => "record revision conflict",
            Self::Store(_) => "gateway storage unavailable",
            Self::Reject(_, m) => m,
        };
        json!({"error":{"message":msg,"type":"gateway_error","code":code.as_u16()}})
    }
    pub fn upstream() -> Self {
        Self::Reject(StatusCode::BAD_GATEWAY, "upstream unavailable")
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.status(), Json(self.body())).into_response()
    }
}
