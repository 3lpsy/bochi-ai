#[cfg(not(target_arch = "wasm32"))]
mod native;
mod url;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::HttpTransport;
pub use url::segment;
pub(crate) use url::validate_path;
#[cfg(target_arch = "wasm32")]
pub use web::HttpTransport;
