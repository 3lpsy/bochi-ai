use std::sync::OnceLock;

static DB_ERROR_LOGGER: OnceLock<fn(&str)> = OnceLock::new();

/// Install a structured logger for underlying database errors mapped into `StoreError::Database`.
pub fn set_db_error_logger(logger: fn(&str)) {
    let _ = DB_ERROR_LOGGER.set(logger);
}

pub(crate) fn log_db_error(error: &impl std::fmt::Display) {
    let message = error.to_string();
    if let Some(logger) = DB_ERROR_LOGGER.get() {
        logger(&message);
    } else {
        eprintln!("record-store database error: {message}");
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("record version conflict")]
    Conflict,
    #[error("storage is unavailable")]
    Database,
    #[error("invalid record")]
    Invalid,
    #[error("credential encryption failed")]
    Crypto,
}
impl From<sea_orm::DbErr> for StoreError {
    fn from(error: sea_orm::DbErr) -> Self {
        log_db_error(&error);
        Self::Database
    }
}
