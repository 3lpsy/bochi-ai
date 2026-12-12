/// A first call with a new key against this gateway's OpenAI-compatible model list.
pub(crate) fn curl(secret: &str) -> String {
    let origin = web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_default();
    format!("curl {origin}/v1/models \\\n  -H \"Authorization: Bearer {secret}\"")
}
