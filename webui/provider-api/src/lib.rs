//! Browser API client provider and same-origin transport with RUM and session expiry hooks.

mod context;
mod expiry;
mod provider;
mod transport;

pub use context::{ApiContext, WebApiClient, current_client};
pub use provider::{ApiProvider, use_api};
pub use transport::WebTransport;
