use serde_json::Value;

pub(super) fn is_reference_field(name: &str) -> bool {
    name.split(['[', ']', '.']).any(|part| {
        matches!(
            part,
            "previous_response_id"
                | "conversation"
                | "file_id"
                | "fileId"
                | "file_ids"
                | "input_file_id"
                | "file_url"
                | "fileUrl"
                | "file_uri"
                | "fileUri"
                | "vector_store_ids"
                | "container"
                | "container_id"
                | "approval_request_id"
                | "skill_id"
                | "assistant_id"
                | "thread_id"
                | "fileData"
                | "file_data"
                | "cachedContent"
                | "cached_content"
                | "fileSearchStoreNames"
                | "file_search_store_names"
        )
    })
}

pub(super) fn is_remote_resource_query(query: &str) -> bool {
    url::form_urlencoded::parse(query.as_bytes()).any(|(name, _)| is_reference_field(&name))
}

pub(super) fn is_remote_state_required(value: &Value) -> bool {
    let referenced_item = value
        .get("input")
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items.iter().any(|item| {
                item.get("id").is_some_and(Value::is_string)
                    && item["type"].is_null()
                    && item["role"].is_null()
            })
        });
    value["store"] == true || referenced_item || is_remote_resource_reference_in(value, true)
}

fn is_remote_resource_reference(value: &Value) -> bool {
    is_remote_resource_reference_in(value, false)
}

fn is_remote_resource_reference_in(value: &Value, is_root: bool) -> bool {
    match value {
        Value::Array(items) => items.iter().any(is_remote_resource_reference),
        Value::Object(fields) => {
            let kind = fields.get("type").and_then(Value::as_str);
            fields.iter().any(|(name, child)| match name.as_str() {
                "tools" if child.is_array() => child
                    .as_array()
                    .is_some_and(|items| items.iter().any(is_tool_remote_resource)),
                "functions" if child.is_array() => child
                    .as_array()
                    .is_some_and(|items| items.iter().any(is_function_decl_remote_resource)),
                "generationConfig" | "generation_config" if child.is_object() => {
                    is_object_remote_resource_except(
                        child,
                        &[
                            "responseSchema",
                            "responseJsonSchema",
                            "response_schema",
                            "response_json_schema",
                        ],
                    )
                }
                // Structured-output schemas and client tool-call arguments are client data.
                "json_schema" | "schema" if kind == Some("json_schema") => false,
                "input" if !is_root && kind == Some("tool_use") && child.is_object() => false,
                "functionCall" | "function_call" if child.is_object() => {
                    is_object_remote_resource_except(child, &["args"])
                }
                "functionResponse" | "function_response" if child.is_object() => {
                    is_object_remote_resource_except(child, &["response"])
                }
                _ => is_field_remote_resource(name, child),
            })
        }
        _ => false,
    }
}

/// True when `value` is a non-empty inline `data:` URL or plain base64 string (never a remote URL or object).
pub(crate) fn is_inline_file_data(value: &Value) -> bool {
    let Some(raw) = value.as_str() else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed
        .as_bytes()
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"data:"))
    {
        return trimmed.contains(',');
    }
    trimmed.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'+' | b'/' | b'=' | b'-' | b'_' | b'\r' | b'\n' | b' ' | b'\t'
            )
    })
}

fn is_field_remote_resource(name: &str, child: &Value) -> bool {
    match name {
        "file_data" | "fileData" => !is_inline_file_data(child),
        "audio" | "voice" => child.get("id").is_some() || is_remote_resource_reference(child),
        "prompt" if child.is_object() => true,
        "type"
            if matches!(
                child.as_str(),
                Some("item_reference" | "file_search" | "code_interpreter" | "mcp")
            ) =>
        {
            true
        }
        _ => is_reference_field(name) || is_remote_resource_reference(child),
    }
}

/// Inspects a tool declaration while skipping client-defined parameter schemas.
fn is_tool_remote_resource(tool: &Value) -> bool {
    let Value::Object(fields) = tool else {
        return is_remote_resource_reference(tool);
    };
    match fields.get("type").and_then(Value::as_str) {
        Some("function") => fields.iter().any(|(name, child)| match name.as_str() {
            "parameters" => false,
            "function" if child.is_object() => is_function_decl_remote_resource(child),
            _ => is_field_remote_resource(name, child),
        }),
        Some("custom") => fields.iter().any(|(name, child)| match name.as_str() {
            "format" | "input_schema" => false,
            _ => is_field_remote_resource(name, child),
        }),
        None => fields.iter().any(|(name, child)| match name.as_str() {
            "input_schema" => false,
            "function" if child.is_object() => is_function_decl_remote_resource(child),
            "functionDeclarations" | "function_declarations" if child.is_array() => child
                .as_array()
                .is_some_and(|items| items.iter().any(is_function_decl_remote_resource)),
            _ => is_field_remote_resource(name, child),
        }),
        Some(_) => is_remote_resource_reference(tool),
    }
}

/// Inspects a function declaration while skipping its parameter and response schemas.
fn is_function_decl_remote_resource(decl: &Value) -> bool {
    is_object_remote_resource_except(
        decl,
        &[
            "parameters",
            "parametersJsonSchema",
            "parameters_json_schema",
            "response",
            "responseJsonSchema",
            "response_json_schema",
        ],
    )
}

fn is_object_remote_resource_except(value: &Value, ignored: &[&str]) -> bool {
    let Value::Object(fields) = value else {
        return is_remote_resource_reference(value);
    };
    fields.iter().any(|(name, child)| {
        !ignored.contains(&name.as_str()) && is_field_remote_resource(name, child)
    })
}

#[cfg(test)]
mod tests;
