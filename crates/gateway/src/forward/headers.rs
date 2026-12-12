use crate::body::Payload;
use axum::http::{HeaderMap, HeaderValue, header::HeaderName};
use serde_json::{Value, json};

pub(super) fn is_retryable_status(status: u16) -> bool {
    matches!(status, 401 | 403 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// Deduplicates `anthropic-version` and merges all `anthropic-beta` flags into one header.
pub(super) fn merge_headers(
    caller: &HeaderMap,
    adapter: &[(&'static str, &'static str)],
) -> HeaderMap {
    let mut out = HeaderMap::new();
    for name in [
        "accept",
        "openai-beta",
        "anthropic-version",
        "range",
        "if-none-match",
    ] {
        if let Some(v) = caller.get(name) {
            out.insert(HeaderName::from_static(name), v.clone());
        }
    }
    let mut betas: Vec<String> = Vec::new();
    let mut push_betas = |raw: &str| {
        for flag in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if !betas.iter().any(|existing| existing == flag) {
                betas.push(flag.to_owned());
            }
        }
    };
    for value in caller.get_all("anthropic-beta") {
        if let Ok(s) = value.to_str() {
            push_betas(s);
        }
    }
    for &(k, v) in adapter {
        if k.eq_ignore_ascii_case("anthropic-beta") {
            push_betas(v);
        } else if k.eq_ignore_ascii_case("anthropic-version") {
            if !out.contains_key("anthropic-version") {
                out.insert(
                    HeaderName::from_static("anthropic-version"),
                    HeaderValue::from_static(v),
                );
            }
        } else {
            out.insert(HeaderName::from_static(k), HeaderValue::from_static(v));
        }
    }
    if !betas.is_empty()
        && let Ok(joined) = HeaderValue::from_str(&betas.join(","))
    {
        out.insert(HeaderName::from_static("anthropic-beta"), joined);
    }
    out
}

pub(super) fn attach_compatible(
    payload: &Payload,
    path: &str,
    send: reqwest::RequestBuilder,
) -> reqwest::RequestBuilder {
    if path == "/v1/chat/completions"
        && let Payload::Json(v) = payload
        && v["stream"] == true
        && v.pointer("/stream_options/include_usage") != Some(&json!(true))
    {
        let mut with_usage = v.clone();
        if with_usage.get("stream_options").is_none_or(Value::is_null) {
            with_usage["stream_options"] = json!({});
        }
        with_usage["stream_options"]["include_usage"] = json!(true);
        return send.json(&with_usage);
    }
    payload.attach(send)
}
