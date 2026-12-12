use std::{collections::BTreeMap, fmt};

/// Validation messages keyed by the form field (the wire field name) they belong to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldErrors(BTreeMap<String, String>);

impl FieldErrors {
    pub fn insert(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.0.entry(field.into()).or_insert_with(|| message.into());
    }

    #[must_use]
    pub fn get(&self, field: &str) -> Option<&str> {
        self.0.get(field).map(String::as_str)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// "Fix the highlighted fields." when anything is flagged, for the form's footer.
    #[must_use]
    pub fn summary(&self) -> Option<String> {
        (!self.is_empty()).then(|| self.to_string())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// `Ok` when nothing was flagged, so form checks can end with `errors.into_result()?`.
    pub fn into_result(self) -> Result<(), crate::ApiClientError> {
        if self.is_empty() {
            Ok(())
        } else {
            Err(crate::ApiClientError::Fields(self))
        }
    }
}

impl fmt::Display for FieldErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.len() {
            1 => f.write_str("Fix the highlighted field."),
            _ => f.write_str("Fix the highlighted fields."),
        }
    }
}
