use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct ErrorResponse<T> {
    pub error: ErrorDetail<T>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ErrorDetail<T> {
    pub message: T,
    /// Records that refuse a delete, as "pool <id>" or "model <id>"; empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    /// A stable name for a refusal a client answers rather than shows, such as
    /// `import_needs_account`. Absent on every other error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl<T> ErrorResponse<T> {
    pub fn new(message: T) -> Self {
        Self {
            error: ErrorDetail {
                message,
                blocked_by: Vec::new(),
                code: None,
            },
        }
    }
    pub fn blocked_by(mut self, blocked_by: Vec<String>) -> Self {
        self.error.blocked_by = blocked_by;
        self
    }
    pub fn code(mut self, code: &str) -> Self {
        self.error.code = Some(code.to_owned());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorResponse;
    use serde_json::json;

    #[test]
    fn a_code_travels_only_when_set() {
        let plain = serde_json::to_value(ErrorResponse::new("no")).unwrap();
        assert_eq!(plain, json!({"error":{"message":"no"}}));
        let coded = ErrorResponse::new("choose").code("import_needs_account");
        assert_eq!(
            serde_json::to_value(coded).unwrap(),
            json!({"error":{"message":"choose","code":"import_needs_account"}})
        );
        let read: ErrorResponse<String> = serde_json::from_value(plain).unwrap();
        assert_eq!(read.error.code, None);
    }
}
