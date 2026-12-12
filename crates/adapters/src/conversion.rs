use crate::error::{AdapterError, Result};
use serde_json::{Map, Value, json};
pub(crate) fn object(v: &Value) -> Result<&Map<String, Value>> {
    v.as_object().ok_or(AdapterError::Invalid)
}
pub(crate) fn list(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or(AdapterError::Invalid)
}
pub(crate) fn text(v: &Value) -> Result<&str> {
    v.as_str().ok_or(AdapterError::Invalid)
}
pub(crate) fn allow(v: &Value, fields: &[&str]) -> Result<()> {
    if object(v)?
        .iter()
        .any(|(k, v)| !v.is_null() && !fields.contains(&k.as_str()))
    {
        return Err(AdapterError::Unsupported(
            "an input field has no equivalent on the selected provider",
        ));
    }
    Ok(())
}
pub(crate) fn copy(from: &Value, to: &mut Value, key: &str, new: &str) {
    if let Some(v) = from.get(key).filter(|v| !v.is_null()) {
        to[new] = v.clone();
    }
}
pub(crate) fn inputs(input: &Value) -> Result<Vec<Value>> {
    if let Some(s) = input.as_str() {
        return Ok(vec![
            json!({"role":"user","content":[{"type":"input_text","text":s}]}),
        ]);
    }
    Ok(list(input)?.clone())
}
/// Parses a base64 RFC 2397 data URL into a lowercased MIME type and raw base64 payload.
pub(crate) fn parse_data_url(url: &str) -> Option<(String, &str)> {
    let rest = url
        .get(..5)
        .filter(|p| p.eq_ignore_ascii_case("data:"))
        .map(|_| &url[5..])?;
    let (meta, data) = rest.split_once(',')?;
    let mut params = meta.split(';').map(str::trim);
    let mime = params.next()?;
    let has_base64 = params.any(|p| p.eq_ignore_ascii_case("base64"));
    if !has_base64 || mime.is_empty() || data.is_empty() {
        return None;
    }
    Some((mime.to_ascii_lowercase(), data))
}

pub(crate) fn is_data_url(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
}

pub(crate) fn normalize_format(value: &Value) -> Result<Value> {
    match text(&value["type"])? {
        "text" => Ok(json!({"type":"text"})),
        "json_object" => Ok(json!({"type":"json_object"})),
        "json_schema" => {
            let mut out = value["json_schema"].clone();
            allow(&out, &["name", "schema", "strict", "description"])?;
            if !out["name"].is_string() || !out["schema"].is_object() {
                return Err(AdapterError::Invalid);
            }
            out["type"] = json!("json_schema");
            Ok(out)
        }
        _ => Err(AdapterError::Unsupported("unsupported response format")),
    }
}
