use serde_json::Value;

/// The same request as a shell command against this gateway, for pasting into a terminal.
pub(crate) fn curl(endpoint: &str, body: &Value) -> String {
    command(&origin(), endpoint, body)
}

/// The page's origin, which is the gateway's; a shell variable when the browser gives none.
fn origin() -> String {
    web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_else(|| "$BOCHI_URL".into())
}

fn command(origin: &str, endpoint: &str, body: &Value) -> String {
    let json = serde_json::to_string_pretty(body).unwrap_or_default();
    // Single quotes keep the body literal; an embedded quote closes, escapes and reopens.
    let quoted = json.replace('\'', r"'\''");
    format!(
        "curl -sS \"{origin}{endpoint}\" \\\n  -H \"Authorization: Bearer $BOCHI_KEY\" \\\n  -H \"Content-Type: application/json\" \\\n  -d '{quoted}'"
    )
}

#[cfg(test)]
mod tests {
    use super::command;
    use serde_json::json;

    #[test]
    fn the_body_stays_one_shell_word() {
        let command = command(
            "https://gw.example",
            "/v1/chat/completions",
            &json!({"model":"qwen","messages":[{"role":"user","content":"it's"}]}),
        );
        assert!(command.starts_with("curl -sS \"https://gw.example/v1/chat/completions\""));
        assert!(command.contains("Bearer $BOCHI_KEY"));
        assert!(command.contains(r#""content": "it'\''s""#));
        assert!(command.ends_with("}'"));
    }
}
