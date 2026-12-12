use axum::http::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("response event stream interrupted")]
    Interrupted,
    #[error("stored response not found")]
    Missing,
    #[error("invalid response history input")]
    Invalid,
    #[error("unsupported stored response operation")]
    Unsupported,
    #[error("response history exceeds its limit")]
    Limit,
    #[error("response history storage unavailable")]
    RecordStore,
}
impl Error {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Interrupted => StatusCode::BAD_GATEWAY,
            Self::Missing => StatusCode::NOT_FOUND,
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::Unsupported => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Limit => StatusCode::PAYLOAD_TOO_LARGE,
            Self::RecordStore => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}
impl From<bochi_ai_record_store::StoreError> for Error {
    fn from(_: bochi_ai_record_store::StoreError) -> Self {
        Self::RecordStore
    }
}
impl From<sea_orm::DbErr> for Error {
    fn from(_: sea_orm::DbErr) -> Self {
        Self::RecordStore
    }
}
