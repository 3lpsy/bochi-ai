use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("invalid model request")]
    Invalid,
    #[error("upstream stream is invalid or interrupted")]
    Upstream,
    #[error("upstream response exceeds translation limits")]
    Limit,
}
pub(crate) type Result<T> = std::result::Result<T, Error>;
