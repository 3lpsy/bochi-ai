use bochi_ai_wire_meta::ErrorResponse;
use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

use crate::FieldErrors;

/// Failure returned by [`crate::ApiClient`] methods.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ApiClientError {
    #[error("The gateway could not be reached.")]
    Network,
    #[error("Sign in to continue.")]
    Unauthorized,
    #[error("Access denied.")]
    Forbidden,
    #[error("The record changed. Refresh before saving again.")]
    Conflict,
    /// A delete refused because other records use this one; the message names them.
    #[error("{0}")]
    InUse(String),
    /// Shows the server's own message; the status alone only when the server sent none.
    #[error("{}", rejected_text(*.0, .1))]
    Rejected(u16, String),
    /// A refusal the server names with a code, so a caller can answer it instead of showing
    /// it: the code, then the server's message.
    #[error("{}", rejected_text(400, .1))]
    Coded(String, String),
    #[error("The gateway response was invalid.")]
    Invalid,
    #[error("{0}")]
    Fields(FieldErrors),
}

impl ApiClientError {
    /// Decodes a non-2xx HTTP response using the gateway's error envelope.
    #[must_use]
    pub(crate) fn from_response(status: u16, body: &str) -> Self {
        let value: Value = serde_json::from_str(body).unwrap_or_default();
        match status {
            401 => Self::Unauthorized,
            403 => Self::Forbidden,
            409 => ErrorResponse::<String>::deserialize(&value)
                .ok()
                .filter(|b| !b.error.blocked_by.is_empty())
                .map_or(Self::Conflict, |b| {
                    Self::InUse(b.error.message.chars().take(300).collect())
                }),
            status => {
                let reason = ErrorResponse::<&str>::deserialize(&value)
                    .map(|body| body.error.message)
                    .ok()
                    .or_else(|| {
                        value
                            .get("message")
                            .or_else(|| value.get("error"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or("Request failed");
                let text = reason.chars().take(300).collect();
                match error_code(&value) {
                    Some(code) => Self::Coded(code, text),
                    None => Self::Rejected(status, text),
                }
            }
        }
    }

    /// HTTP status code when the server answered.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        match self {
            Self::Unauthorized => Some(401),
            Self::Forbidden => Some(403),
            Self::Conflict | Self::InUse(_) => Some(409),
            Self::Rejected(status, _) => Some(*status),
            Self::Coded(_, _) => Some(400),
            Self::Network | Self::Invalid | Self::Fields(_) => None,
        }
    }

    /// Raw server refusal message when the server returned one.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Rejected(_, text) | Self::Coded(_, text) | Self::InUse(text) => Some(text),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_unauthorized(&self) -> bool {
        matches!(self, Self::Unauthorized)
    }

    #[must_use]
    pub const fn is_forbidden(&self) -> bool {
        matches!(self, Self::Forbidden)
    }

    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self.status(), Some(404))
    }
}

// Server messages are terse ("select an existing team"); show them as a sentence.
fn rejected_text(status: u16, message: &str) -> String {
    let text = message.trim();
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return format!("The gateway refused the request (HTTP {status}).");
    };
    let mut out: String = first.to_uppercase().chain(chars).collect();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// The `error.code` of an error body, when it is a short machine name.
fn error_code(body: &Value) -> Option<String> {
    let code = body.get("error")?.get("code")?.as_str()?;
    let is_name = (1..=64).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    is_name.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::error_code;
    use serde_json::json;

    #[test]
    fn only_a_machine_name_under_error_is_a_code() {
        let body = json!({"error":{"message":"Choose an account.","code":"import_needs_account"}});
        assert_eq!(error_code(&body).as_deref(), Some("import_needs_account"));
        for body in [
            json!({"error":{"message":"import_needs_account"}}),
            json!({"code":"import_needs_account"}),
            json!({"error":{"message":"m","code":"Not A Name"}}),
            json!({"error":{"message":"m","code":""}}),
            json!({"error":{"message":"m","code":7}}),
            json!({"error":"plain"}),
        ] {
            assert_eq!(error_code(&body), None, "{body}");
        }
    }
}
