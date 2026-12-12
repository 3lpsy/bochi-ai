/// An option for a select or picker. `hint` is a muted second line, usually the record ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    pub hint: Option<String>,
}

impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            hint: None,
        }
    }
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    /// Case-insensitive match on the label, value and hint.
    pub fn is_match(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || [Some(&self.label), Some(&self.value), self.hint.as_ref()]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&query))
    }
}
