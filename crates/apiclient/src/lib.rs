//! Dual-target HTTP API client for the browser and native callers.

mod client;
mod error;
mod failure;
mod fields;
mod http;
mod request;
mod stream;
mod transport;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use client::ApiClient;
pub use error::ApiClientError;
pub use failure::ApiFailure;
pub use fields::FieldErrors;
pub use http::{HttpTransport, segment};
pub use request::{ApiRequest, ApiResponse, Method};
pub use stream::ApiStream;
pub use transport::Transport;
