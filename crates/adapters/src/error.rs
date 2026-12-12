use thiserror::Error;
#[derive(Debug, Error)]
pub enum AdapterError {
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("invalid model request")]
    Invalid,
    #[error("upstream stream is invalid or interrupted")]
    Upstream,
    #[error("upstream response exceeds translation limits")]
    Limit,
}
pub(crate) type Result<T> = std::result::Result<T, AdapterError>;
impl From<bochi_ai_antigravity::Error> for AdapterError {
    fn from(e: bochi_ai_antigravity::Error) -> Self {
        use bochi_ai_antigravity::Error;
        match e {
            Error::Unsupported(why) => Self::Unsupported(why),
            Error::Invalid => Self::Invalid,
            Error::Upstream => Self::Upstream,
            Error::Limit => Self::Limit,
        }
    }
}
