use super::error::Failure;
use bochi_ai_subscriptions::Destination;
pub fn upstream_url(
    dst: &Destination,
    path: &str,
    query: Option<&str>,
) -> Result<url::Url, Failure> {
    let mut url = url::Url::parse(&dst.base_url).map_err(|_| Failure::upstream())?;
    // Cloud Code names its operations `/v1internal:<method>` at the host root.
    if path.starts_with("/v1internal:") {
        url.set_path(path);
        url.set_query(query);
        return Ok(url);
    }
    let base = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/v1")
        .trim_end_matches("/v1beta");
    let (prefix, suffix) = if let Some(s) = path.strip_prefix("/upload/v1beta/") {
        (format!("{base}/upload/v1beta"), s)
    } else if let Some(s) = path.strip_prefix("/v1beta/") {
        (format!("{base}/v1beta"), s)
    } else if let Some(s) = path.strip_prefix("/v1/") {
        (url.path().trim_end_matches('/').to_owned(), s)
    } else {
        return Err(Failure::invalid("invalid upstream path"));
    };
    url.set_path(&format!("{prefix}/{suffix}"));
    if let Some(q) = query {
        for (name, value) in url::form_urlencoded::parse(q.as_bytes()) {
            if matches!(
                name.as_ref(),
                "key" | "api_key" | "access_token" | "model" | "organization" | "project"
            ) {
                return Err(Failure::invalid("reserved upstream query parameter"));
            }
            url.query_pairs_mut().append_pair(&name, &value);
        }
    }
    Ok(url)
}
