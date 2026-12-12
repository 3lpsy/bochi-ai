use crate::{
    contents::{parts, turns},
    error::{Error, Result},
};
use serde_json::{Value, json};

pub const STREAM_PATH: &str = "/v1internal:streamGenerateContent";
pub const STREAM_QUERY: &str = "alt=sse";
// Cloud Code refuses newer models to clients it takes for older than 2.23.0. This is the
// Antigravity release and build CLIProxyAPI reports (`internal/misc/antigravity_version.go`).
pub const USER_AGENT: &str =
    "antigravity/hub/2.37.0 (aidev_client; os_type=darwin; arch=arm64; cl=1033035865)";

const FIELDS: &[&str] = &[
    "model",
    "input",
    "instructions",
    "stream",
    "max_output_tokens",
    "temperature",
    "top_p",
    "stop",
    "tool_choice",
    "tools",
    "parallel_tool_calls",
    "text",
    "store",
];

fn inputs(input: &Value) -> Result<Vec<Value>> {
    match input {
        Value::String(s) => Ok(vec![json!({"role":"user","content":s})]),
        Value::Array(items) => Ok(items.clone()),
        _ => Err(Error::Invalid),
    }
}

fn present<'a>(body: &'a Value, key: &str) -> Option<&'a Value> {
    body.get(key).filter(|v| !v.is_null())
}

// Antigravity keys a conversation by a signed 64-bit decimal: FNV-1a of its first user text
// (CLIProxyAPI `generateStableSessionIDFromContents`).
fn session(contents: &[Value]) -> String {
    let first = contents
        .iter()
        .filter(|c| c["role"] == "user")
        .flat_map(|c| c["parts"].as_array().into_iter().flatten())
        .find_map(|p| p["text"].as_str().filter(|t| !t.is_empty()));
    let Some(text) = first else {
        return (uuid::Uuid::new_v4().as_u128() as i64).to_string();
    };
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    (hash as i64).to_string()
}

fn tools(list: &Value) -> Result<Option<Value>> {
    let mut declarations = vec![];
    for tool in list.as_array().ok_or(Error::Invalid)? {
        if tool["type"] != "function" {
            return Err(Error::Unsupported(
                "hosted tools require a provider supporting this tool type",
            ));
        }
        let mut spec = json!({
            "name": tool["name"].as_str().ok_or(Error::Invalid)?,
            "parametersJsonSchema": present(tool, "parameters")
                .cloned()
                .unwrap_or_else(|| json!({"type":"object","properties":{}})),
        });
        if let Some(description) = present(tool, "description") {
            spec["description"] = description.clone();
        }
        declarations.push(spec);
    }
    if declarations.is_empty() {
        return Ok(None);
    }
    Ok(Some(json!([{"functionDeclarations":declarations}])))
}

fn tool_config(choice: &Value) -> Result<Value> {
    let config = match choice {
        Value::String(s) if s == "auto" => json!({"mode":"AUTO"}),
        Value::String(s) if s == "required" => json!({"mode":"ANY"}),
        Value::String(s) if s == "none" => json!({"mode":"NONE"}),
        v if v["type"] == "function" => {
            let name = v["name"].as_str().ok_or(Error::Invalid)?;
            json!({"mode":"ANY","allowedFunctionNames":[name]})
        }
        _ => return Err(Error::Unsupported("unsupported tool choice")),
    };
    Ok(json!({"functionCallingConfig":config}))
}

fn generation(body: &Value) -> Result<Value> {
    let mut config = json!({});
    for (from, to) in [
        ("temperature", "temperature"),
        ("top_p", "topP"),
        ("max_output_tokens", "maxOutputTokens"),
    ] {
        if let Some(v) = present(body, from) {
            config[to] = v.clone();
        }
    }
    if let Some(stop) = present(body, "stop") {
        config["stopSequences"] = if stop.is_string() {
            json!([stop])
        } else {
            stop.clone()
        };
    }
    match body.pointer("/text/format/type").and_then(Value::as_str) {
        None | Some("text") => {}
        Some("json_object") => config["responseMimeType"] = json!("application/json"),
        Some(_) => {
            return Err(Error::Unsupported(
                "this provider takes no JSON schema response format",
            ));
        }
    }
    Ok(config)
}

/// Wraps a Responses request in the envelope Cloud Code's `v1internal` generate calls take.
/// `project` is the account's Cloud project from sign-in.
pub fn to_generate(body: &Value, model: &str, project: Option<&str>) -> Result<Value> {
    let fields = body.as_object().ok_or(Error::Invalid)?;
    if fields
        .iter()
        .any(|(k, v)| !v.is_null() && !FIELDS.contains(&k.as_str()))
    {
        return Err(Error::Unsupported(
            "an input field has no equivalent on the selected provider",
        ));
    }
    if body["store"] == true {
        return Err(Error::Unsupported(
            "storing Responses on this provider is unsupported",
        ));
    }
    let mut system = match present(body, "instructions") {
        Some(v) => parts(v)?,
        None => vec![],
    };
    let contents = turns(&inputs(&body["input"])?, &mut system)?;
    let mut request = json!({"sessionId":session(&contents),"contents":contents});
    if !system.is_empty() {
        request["systemInstruction"] = json!({"role":"user","parts":system});
    }
    let config = generation(body)?;
    if config.as_object().is_some_and(|c| !c.is_empty()) {
        request["generationConfig"] = config;
    }
    if let Some(list) = present(body, "tools")
        && let Some(declared) = tools(list)?
    {
        request["tools"] = declared;
    }
    if let Some(choice) = present(body, "tool_choice") {
        request["toolConfig"] = tool_config(choice)?;
    }
    let mut envelope = json!({
        "model": model,
        "userAgent": "antigravity",
        "requestType": "agent",
        "requestId": format!("agent/{}", uuid::Uuid::new_v4()),
        "request": request,
    });
    if let Some(project) = project {
        envelope["project"] = json!(project);
    }
    Ok(envelope)
}
