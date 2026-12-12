use bochi_ai_record_store::StoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SubscriptionError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error(
        "Account {0} is on another provider or plan than the pool. Remove it from the pool or sign it in again."
    )]
    MemberMismatch(String),
    /// An imported credential file names no account while the provider has some to choose from.
    #[error("This file names no account. Choose the account it belongs to, or create a new one.")]
    ImportNeedsAccount,
    #[error("record missing")]
    Missing,
    #[error("configuration changed; retry")]
    Conflict,
    #[error("no eligible upstream")]
    Unavailable,
    #[error("subscription pool exhausted")]
    Exhausted(Vec<String>),
    #[error("provider authentication required")]
    Unauthorized,
    #[error("provider rejected the request")]
    Upstream,
    #[error("storage unavailable")]
    Storage,
}

impl From<StoreError> for SubscriptionError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Conflict => Self::Conflict,
            StoreError::Invalid => Self::Invalid("invalid stored value"),
            _ => Self::Storage,
        }
    }
}

impl From<bochi_ai_wire_providers::ProviderUrlError> for SubscriptionError {
    fn from(error: bochi_ai_wire_providers::ProviderUrlError) -> Self {
        Self::Invalid(error.0)
    }
}
