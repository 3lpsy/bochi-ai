use crate::{ApiClientError, ApiRequest};

/// Required on gateway console API requests; cross-site pages cannot set it without CORS.
pub(crate) const REQUEST_HEADER: &str = "x-bochi-request";

/// Trims trailing slashes so joined paths never carry a double slash.
pub(crate) fn base(raw: &str) -> String {
    raw.trim_end_matches('/').to_owned()
}

/// Rejects scheme-relative or backslash paths so requests stay on the configured origin.
pub(crate) fn validate_path(path: &str) -> Result<(), ApiClientError> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return Err(ApiClientError::Invalid);
    }
    Ok(())
}

/// Builds the full request URL from the transport base, path, and optional query.
pub(crate) fn join(base: &str, request: &ApiRequest) -> String {
    let tail = request.path_and_query();
    if base.is_empty() {
        tail
    } else {
        format!("{base}{tail}")
    }
}

/// Percent-encodes a single URL path segment.
#[must_use]
pub fn segment(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
