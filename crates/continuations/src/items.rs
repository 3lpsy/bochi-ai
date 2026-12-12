use crate::{Error, MAX_BYTES, MAX_ITEMS, Stored};
use serde_json::{Value, json};

pub(crate) fn check(items: &[Value]) -> Result<(), Error> {
    if items.len() > MAX_ITEMS
        || serde_json::to_vec(items).map_err(|_| Error::Invalid)?.len() > MAX_BYTES
    {
        return Err(Error::Limit);
    }
    if items.iter().any(|item| !item.is_object()) {
        return Err(Error::Invalid);
    }
    Ok(())
}
pub(crate) fn input(input: Option<&Value>) -> Result<Vec<Value>, Error> {
    let values = match input {
        Some(Value::String(s)) => {
            vec![json!({"type":"message","role":"user","content":[{"type":"input_text","text":s}]})]
        }
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Null) | None => Vec::new(),
        _ => return Err(Error::Invalid),
    };
    check(&values)?;
    Ok(values)
}
pub(crate) fn replay(stored: Stored) -> Result<Vec<Value>, Error> {
    let mut history = stored.input;
    for item in stored.response["output"].as_array().ok_or(Error::Invalid)? {
        match item["type"].as_str() {
            Some("function_call" | "custom_tool_call") => {
                let mut call = item.clone();
                let fields = call.as_object_mut().ok_or(Error::Invalid)?;
                fields.remove("id");
                fields.remove("status");
                history.push(call);
            }
            Some("message") if item["role"] == "assistant" => {
                let mut parts = Vec::new();
                for part in item["content"].as_array().ok_or(Error::Invalid)? {
                    let replayed = match part["type"].as_str() {
                        Some("output_text") => {
                            let text = part["text"].as_str().ok_or(Error::Invalid)?;
                            json!({"type":"output_text","text":text})
                        }
                        Some("refusal") => {
                            let refusal = part["refusal"].as_str().ok_or(Error::Invalid)?;
                            json!({"type":"refusal","refusal":refusal})
                        }
                        _ => return Err(Error::Unsupported),
                    };
                    parts.push(replayed);
                }
                history.push(json!({"role":"assistant","content":parts}));
            }
            Some("reasoning") if item["encrypted_content"].is_string() => {
                let mut reasoning = item.clone();
                reasoning
                    .as_object_mut()
                    .ok_or(Error::Invalid)?
                    .remove("id");
                history.push(reasoning);
            }
            Some("reasoning") if item["encrypted_content"].is_null() => {}
            Some(
                "web_search_call"
                | "file_search_call"
                | "code_interpreter_call"
                | "image_generation_call"
                | "mcp_call"
                | "compaction",
            ) => {}
            _ => return Err(Error::Unsupported),
        }
    }
    Ok(history)
}
pub fn list_inputs(
    stored: &Stored,
    after: Option<&str>,
    before: Option<&str>,
    order: &str,
    limit: usize,
) -> Result<Value, Error> {
    if !matches!(order, "asc" | "desc")
        || !(1..=100).contains(&limit)
        || after.is_some() && before.is_some()
    {
        return Err(Error::Invalid);
    }
    let response = stored.response["id"].as_str().ok_or(Error::Invalid)?;
    let mut items = Vec::with_capacity(stored.input.len());
    for (index, v) in stored.input.iter().enumerate() {
        let mut item = v.clone();
        item["id"] = json!(format!(
            "item_{}_{index}",
            response.trim_start_matches("resp_bochi_")
        ));
        if item["role"].is_string() && item.get("type").is_none() {
            item["type"] = json!("message");
        }
        items.push(item)
    }
    if order == "desc" {
        items.reverse()
    }
    let idx = |cursor: &str| {
        items
            .iter()
            .position(|v| v["id"] == cursor)
            .ok_or(Error::Invalid)
    };
    let start = after.map(idx).transpose()?.map_or(0, |i| i + 1);
    let end = before.map(idx).transpose()?.unwrap_or(items.len());
    let page = &items[start..end];
    let results = if before.is_some() {
        &page[page.len().saturating_sub(limit)..]
    } else {
        &page[..limit.min(page.len())]
    };
    Ok(
        json!({"object":"list","data":results,"first_id":results.first().map(|v|&v["id"]),"last_id":results.last().map(|v|&v["id"]),"has_more":page.len()>limit}),
    )
}
