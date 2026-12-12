use serde_json::{Map, Value};

/// True when the provider reads input the body does not carry, or whose token count its bytes
/// do not bound: remote media, documents and tools the provider runs itself.
pub(crate) fn is_external(value: &Value) -> bool {
    is_external_in(value, true)
}

fn is_external_in(value: &Value, is_root: bool) -> bool {
    match value {
        Value::Object(fields) => {
            if is_document(fields) {
                return true;
            }
            let kind = fields.get("type").and_then(Value::as_str);
            fields.iter().any(|(name, child)| match name.as_str() {
                "tools" => {
                    !is_client_tools(child)
                        || child
                            .as_array()
                            .is_some_and(|items| items.iter().any(is_tool_external))
                }
                "functions" if child.is_array() => child
                    .as_array()
                    .is_some_and(|items| items.iter().any(is_function_decl_external)),
                "generationConfig" | "generation_config" if child.is_object() => {
                    is_object_external_except(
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
                    is_object_external_except(child, &["args"])
                }
                "functionResponse" | "function_response" if child.is_object() => {
                    is_object_external_except(child, &["response"])
                }
                _ => is_field_external(name, child),
            })
        }
        Value::Array(items) => items.iter().any(|item| is_external_in(item, false)),
        _ => false,
    }
}

fn is_field_external(name: &str, child: &Value) -> bool {
    match name {
        "image_url" | "image" | "file_url" | "video_url" | "audio_url" | "url" | "uri"
        | "fileUri" | "file_uri"
            if child.as_str().is_some_and(is_remote) =>
        {
            true
        }
        _ => is_external_in(child, false),
    }
}

fn is_tool_external(tool: &Value) -> bool {
    let Value::Object(fields) = tool else {
        return is_external_in(tool, false);
    };
    match fields.get("type").and_then(Value::as_str) {
        Some("function") => fields.iter().any(|(name, child)| match name.as_str() {
            "parameters" => false,
            "function" if child.is_object() => is_function_decl_external(child),
            _ => is_field_external(name, child),
        }),
        Some("custom") => fields.iter().any(|(name, child)| match name.as_str() {
            "format" | "input_schema" => false,
            _ => is_field_external(name, child),
        }),
        None => fields.iter().any(|(name, child)| match name.as_str() {
            "input_schema" => false,
            "function" if child.is_object() => is_function_decl_external(child),
            "functionDeclarations" | "function_declarations" if child.is_array() => child
                .as_array()
                .is_some_and(|items| items.iter().any(is_function_decl_external)),
            _ => is_field_external(name, child),
        }),
        Some(_) => true,
    }
}

fn is_function_decl_external(decl: &Value) -> bool {
    is_object_external_except(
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

fn is_object_external_except(value: &Value, ignored: &[&str]) -> bool {
    let Value::Object(fields) = value else {
        return is_external_in(value, false);
    };
    fields
        .iter()
        .any(|(name, child)| !ignored.contains(&name.as_str()) && is_field_external(name, child))
}

fn is_remote(reference: &str) -> bool {
    !reference
        .as_bytes()
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"data:"))
        && reference
            .chars()
            .take(16)
            .collect::<String>()
            .contains("://")
}

/// A page of a document can cost more tokens than its encoded bytes.
fn is_document(fields: &Map<String, Value>) -> bool {
    let text = |name: &str| fields.get(name).and_then(Value::as_str);
    matches!(text("type"), Some("document" | "input_file" | "file"))
        || ["media_type", "mimeType", "mime_type"]
            .iter()
            .any(|name| text(name).is_some_and(|v| v.eq_ignore_ascii_case("application/pdf")))
        || ["url", "image_url", "file_data"].iter().any(|name| {
            text(name).is_some_and(|v| {
                v.as_bytes()
                    .get(..20)
                    .is_some_and(|p| p.eq_ignore_ascii_case(b"data:application/pdf"))
            })
        })
}

/// Function tools the client runs are sent whole. Any other tool is run by the provider, which
/// feeds its results back as input the gateway never sees.
fn is_client_tools(tools: &Value) -> bool {
    let Value::Array(tools) = tools else {
        return false;
    };
    tools.iter().all(|tool| {
        let Value::Object(fields) = tool else {
            return false;
        };
        match fields.get("type") {
            Some(kind) => matches!(kind.as_str(), Some("function" | "custom")),
            None => {
                fields.contains_key("input_schema")
                    || fields.contains_key("function")
                    || (!fields.is_empty()
                        && fields.keys().all(|name| {
                            matches!(
                                name.as_str(),
                                "functionDeclarations" | "function_declarations"
                            )
                        }))
            }
        }
    })
}
