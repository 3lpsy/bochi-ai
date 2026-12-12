use validator::ValidationError;

pub fn is_catalog_id(id: &str) -> bool {
    crate::is_valid_id(id) && !id.contains(':')
}
pub fn validate_catalog_id(id: &str) -> Result<(), ValidationError> {
    is_catalog_id(id)
        .then_some(())
        .ok_or_else(|| ValidationError::new("identifier"))
}
pub fn validate_label(label: &str) -> Result<(), ValidationError> {
    ((1..=128).contains(&label.len()) && !label.chars().any(char::is_control))
        .then_some(())
        .ok_or_else(|| ValidationError::new("label"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{is_reserved_id, is_valid_id};

    #[test]
    fn identifier_rules_allow_at_and_reject_dot_segments_and_catalog_colons() {
        assert!(is_valid_id("ops@east"));
        assert!(is_valid_id("provider:openai"));
        assert!(!is_valid_id("."));
        assert!(!is_valid_id(".."));
        assert!(!is_valid_id(""));
        assert!(is_catalog_id("ops@east"));
        assert!(!is_catalog_id("provider:openai"));
        assert!(!is_catalog_id("."));
        assert!(!is_catalog_id(".."));
        assert!(is_reserved_id("new"));
        assert!(!is_reserved_id("new-model"));
    }
}
