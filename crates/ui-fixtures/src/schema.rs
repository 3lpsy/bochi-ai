//! Wire schema for `uishot` fixture bundles.

use std::collections::BTreeMap;

use bochi_ai_wire_meta::{ErrorDetail, ErrorResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Current `uishot` fixture schema version.
pub const SCHEMA_VERSION: u32 = 1;

/// Full fixture bundle emitted by `--all` or no arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureBundle {
    pub schema_version: u32,
    pub base_path: String,
    pub scenarios: BTreeMap<String, Scenario>,
}

/// One mocked browser state and its API route responses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub description: String,
    pub cookies: BTreeMap<String, String>,
    pub local_storage: BTreeMap<String, String>,
    pub clock_epoch_ms: i64,
    pub routes: Vec<Route>,
    pub sse: Vec<SseEvent>,
}

/// One mocked HTTP response serialized from a real `bochi-ai-wire-*` DTO.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_contains: Option<String>,
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Value,
}

impl Route {
    /// Builds a 200 JSON GET route from a typed wire DTO.
    pub fn get_ok<T: Serialize>(
        path: impl Into<String>,
        data: &T,
    ) -> Result<Self, serde_json::Error> {
        Self::json("GET", path, 200, data)
    }

    /// Builds a 200 JSON POST route (such as capture search) from a typed wire DTO.
    pub fn post_ok<T: Serialize>(
        path: impl Into<String>,
        data: &T,
    ) -> Result<Self, serde_json::Error> {
        Self::json("POST", path, 200, data)
    }

    /// Builds a 200 JSON PUT route from a typed wire DTO.
    pub fn put_ok<T: Serialize>(
        path: impl Into<String>,
        data: &T,
    ) -> Result<Self, serde_json::Error> {
        Self::json("PUT", path, 200, data)
    }

    /// Builds a 200 non-JSON POST route (such as an SSE response stream).
    #[must_use]
    pub fn post_text(
        path: impl Into<String>,
        content_type: impl Into<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            method: "POST".to_owned(),
            path: path.into(),
            body_contains: None,
            status: 200,
            headers: BTreeMap::from([("content-type".to_owned(), content_type.into())]),
            body: Value::String(body.into()),
        }
    }

    /// Builds an error JSON GET route matching the gateway's `ErrorResponse` envelope.
    pub fn get_error(
        path: impl Into<String>,
        status: u16,
        message: impl Into<String>,
    ) -> Result<Self, serde_json::Error> {
        Self::error("GET", path, status, message)
    }

    /// Builds an error JSON POST route matching the gateway's `ErrorResponse` envelope.
    pub fn post_error(
        path: impl Into<String>,
        status: u16,
        message: impl Into<String>,
    ) -> Result<Self, serde_json::Error> {
        Self::error("POST", path, status, message)
    }

    /// Builds a 409 DELETE route with `blocked_by` records so clients decode `ApiError::InUse`.
    pub fn delete_in_use(
        path: impl Into<String>,
        message: impl Into<String>,
        blocked_by: Vec<String>,
    ) -> Result<Self, serde_json::Error> {
        let envelope = ErrorResponse {
            error: ErrorDetail {
                message: message.into(),
                blocked_by,
                code: None,
            },
        };
        Self::json("DELETE", path, 409, &envelope)
    }

    /// Restricts matching to requests whose body contains `needle`.
    #[must_use]
    pub fn with_body_contains(mut self, needle: impl Into<String>) -> Self {
        self.body_contains = Some(needle.into());
        self
    }

    /// Adds or replaces one HTTP response header on this mocked route.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    fn json<T: Serialize>(
        method: &str,
        path: impl Into<String>,
        status: u16,
        data: &T,
    ) -> Result<Self, serde_json::Error> {
        Ok(Self {
            method: method.to_owned(),
            path: path.into(),
            body_contains: None,
            status,
            headers: json_headers(),
            body: serde_json::to_value(data)?,
        })
    }

    fn error(
        method: &str,
        path: impl Into<String>,
        status: u16,
        message: impl Into<String>,
    ) -> Result<Self, serde_json::Error> {
        let envelope = ErrorResponse::new(message.into());
        Self::json(method, path, status, &envelope)
    }
}

/// One mocked server-sent event; empty for standard console pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SseEvent {
    pub path: String,
    pub event: String,
    pub data: Value,
    pub delay_ms: u64,
}

fn json_headers() -> BTreeMap<String, String> {
    BTreeMap::from([("content-type".to_owned(), "application/json".to_owned())])
}
