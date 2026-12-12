use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bochi_ai_record_store::StoreError;
use bochi_ai_wire_meta::ErrorResponse;
use std::borrow::Cow;

pub struct Error(pub StatusCode, pub Cow<'static, str>, pub Vec<String>);
impl Error {
    pub fn new(status: StatusCode, msg: &'static str) -> Self {
        Self(status, Cow::Borrowed(msg), Vec::new())
    }
    pub fn bad(msg: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, msg)
    }
    pub fn database() -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "storage unavailable")
    }
    pub fn missing() -> Self {
        Self::new(StatusCode::NOT_FOUND, "record not found")
    }
    /// A delete refused because other records still point at this one; `blocked_by` names them.
    pub fn in_use(blocked_by: Vec<String>) -> Self {
        let message = format!(
            "Still used by {}. Remove it from those first.",
            blocked_by.join(", ")
        );
        Self(StatusCode::CONFLICT, Cow::Owned(message), blocked_by)
    }
}
impl From<StoreError> for Error {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Conflict => {
                Self::new(StatusCode::CONFLICT, "record changed or already exists")
            }
            _ => Self::database(),
        }
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let body = ErrorResponse::new(self.1).blocked_by(self.2);
        (self.0, Json(body)).into_response()
    }
}
