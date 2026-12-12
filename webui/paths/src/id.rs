/// Why `id` cannot name a new record, matching the gateway's rule, or `None` when it can.
/// `new` is refused because `/<resource>/new` is the create page.
pub fn id_problem(id: &str) -> Option<&'static str> {
    if id.is_empty() {
        Some("Enter an ID.")
    } else if id.len() > 128 {
        Some("Use 128 characters or fewer.")
    } else if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._-:@".contains(&b))
    {
        Some("Use letters, digits and . _ - : @ only.")
    } else if id == "new" {
        Some("\"new\" is reserved. Choose another ID.")
    } else if matches!(id, "." | "..") {
        Some("\".\" and \"..\" are reserved. Choose another ID.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::id_problem;

    #[test]
    fn ids_follow_the_gateway_rule_and_skip_the_create_segment() {
        for good in ["research", "qwen3.8-27b", "ops@east", "newer", "a..b"] {
            assert_eq!(id_problem(good), None, "{good}");
        }
        for bad in ["", "new", ".", "..", "a b", "a/b", &"x".repeat(129)] {
            assert!(id_problem(bad).is_some(), "{bad}");
        }
    }
}
