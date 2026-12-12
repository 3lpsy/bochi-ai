use axum::http::HeaderMap;

const MAX_CLIENT: usize = 64;

/// A short client name from the user agent, such as `OpenAI/Python 1.54.0`, for the request log.
/// The comment part after `(` is dropped: it can carry host and OS details the log does not need.
pub fn client_name(headers: &HeaderMap) -> Option<String> {
    let agent = headers.get("user-agent")?.to_str().ok()?;
    let head = agent.split('(').next().unwrap_or_default();
    let name: String = head
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_CLIENT)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::client_name;
    use axum::http::HeaderMap;

    fn agent(value: &str) -> Option<String> {
        let mut headers = HeaderMap::new();
        headers.insert("user-agent", value.parse().unwrap());
        client_name(&headers)
    }

    #[test]
    fn keeps_the_product_and_drops_the_comment() {
        assert_eq!(
            agent("OpenAI/Python 1.54.0").as_deref(),
            Some("OpenAI/Python 1.54.0")
        );
        assert_eq!(
            agent("claude-cli/2.0.1 (external, cli; host.example)").as_deref(),
            Some("claude-cli/2.0.1")
        );
        assert_eq!(agent(&"a".repeat(300)).map(|n| n.len()), Some(64));
        assert_eq!(agent("  (only a comment)"), None);
        assert_eq!(client_name(&HeaderMap::new()), None);
    }
}
