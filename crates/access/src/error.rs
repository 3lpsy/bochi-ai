use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bochi_ai_record_store::StoreError;
use serde_json::json;

#[derive(thiserror::Error, Debug)]
pub enum AccessError {
    #[error("authentication required")]
    Unauthorized,
    #[error("access denied")]
    Forbidden,
    #[error("invalid {0}")]
    Invalid(&'static str),
    #[error("record not found")]
    Missing,
    #[error("record changed or already exists")]
    Conflict,
    #[error("spending limit reached")]
    Budget,
    #[error("too many requests")]
    RateLimited,
    #[error("gateway storage unavailable")]
    Storage,
    #[error("identity provider unavailable")]
    Provider,
}
impl From<StoreError> for AccessError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Conflict => Self::Conflict,
            _ => Self::Storage,
        }
    }
}
impl From<sea_orm::DbErr> for AccessError {
    fn from(_: sea_orm::DbErr) -> Self {
        Self::Storage
    }
}
impl From<bochi_ai_accounting::Error> for AccessError {
    fn from(e: bochi_ai_accounting::Error) -> Self {
        match e {
            bochi_ai_accounting::Error::Limit => Self::Budget,
            bochi_ai_accounting::Error::Invalid => Self::Invalid("charge"),
            _ => Self::Storage,
        }
    }
}
impl AccessError {
    pub fn body(&self) -> serde_json::Value {
        json!({"error":{"message":self.to_string(),"type":self.status().canonical_reason()}})
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Invalid(_) => StatusCode::BAD_REQUEST,
            Self::Missing => StatusCode::NOT_FOUND,
            Self::Conflict => StatusCode::CONFLICT,
            Self::Budget | Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::Storage | Self::Provider => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}
impl IntoResponse for AccessError {
    fn into_response(self) -> Response {
        (self.status(), Json(self.body())).into_response()
    }
}
