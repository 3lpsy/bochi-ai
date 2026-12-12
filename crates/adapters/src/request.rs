use crate::{
    anthropic, chat,
    conversion::{allow, inputs, object},
    error::{AdapterError, Result},
};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Codex,
    Claude,
    Antigravity,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Native,
    Chat,
    Responses,
}
#[derive(Clone, Copy)]
pub(crate) struct ModelName {
    buf: [u8; 256],
    len: u16,
}
impl ModelName {
    fn new(model: &str) -> Self {
        let mut buf = [0u8; 256];
        let len = model.len().min(buf.len());
        buf[..len].copy_from_slice(&model.as_bytes()[..len]);
        Self {
            buf,
            len: len as u16,
        }
    }
    pub(crate) fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..usize::from(self.len)]).unwrap_or_default()
    }
}
#[derive(Clone, Copy)]
pub struct Reply {
    pub(crate) source: Source,
    pub(crate) format: Format,
    pub(crate) stream: bool,
    pub(crate) usage: bool,
    pub(crate) model: ModelName,
}
impl Reply {
    pub fn is_passthrough(&self) -> bool {
        self.format == Format::Native
    }
    pub fn content_type(&self) -> &'static str {
        if self.stream {
            "text/event-stream"
        } else {
            "application/json"
        }
    }
}
pub struct Prepared {
    pub path: String,
    /// The query the provider's operation needs, replacing the caller's.
    pub query: Option<&'static str>,
    pub body: Value,
    pub headers: Vec<(&'static str, &'static str)>,
    pub reply: Reply,
}

/// `account` is the upstream account or project the signed-in credential belongs to.
pub fn prepare(
    kind: &str,
    path: &str,
    mut body: Value,
    upstream_model: &str,
    account: Option<&str>,
) -> Result<Prepared> {
    object(&body)?;
    if upstream_model.is_empty() || upstream_model.len() > 256 {
        return Err(AdapterError::Invalid);
    }
    let stream = body
        .get("stream")
        .filter(|v| !v.is_null())
        .map(|v| v.as_bool().ok_or(AdapterError::Invalid))
        .transpose()?
        .unwrap_or(false);
    let usage = body
        .pointer("/stream_options/include_usage")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut format = match path {
        "/v1/chat/completions" => Format::Chat,
        "/v1/responses" => Format::Responses,
        _ => Format::Native,
    };
    let mut query = None;
    let (source, upstream_path, headers) = match kind {
        "codex" => {
            if matches!(format, Format::Chat) {
                body = chat::to_responses(&body)?;
            }
            let compact = path == "/v1/responses/compact";
            if compact {
                allow(
                    &body,
                    &["model", "input", "instructions", "prompt_cache_key"],
                )?;
            } else {
                if format == Format::Native {
                    return Err(AdapterError::Unsupported(
                        "this Codex subscription accepts Responses, compact and Chat Completions",
                    ));
                }
                allow(
                    &body,
                    &[
                        "model",
                        "input",
                        "instructions",
                        "tools",
                        "tool_choice",
                        "parallel_tool_calls",
                        "reasoning",
                        "text",
                        "include",
                        "prompt_cache_key",
                        "stream",
                        "store",
                    ],
                )?;
                if body["store"] == true {
                    return Err(AdapterError::Unsupported(
                        "this subscription cannot store Responses",
                    ));
                }
                body["store"] = json!(false);
                body["stream"] = json!(true);
                if format == Format::Responses && stream {
                    format = Format::Native;
                }
            }
            body["input"] = json!(inputs(&body["input"])?);
            if body["instructions"].is_null() {
                body["instructions"] = json!("");
            }
            (
                Source::Codex,
                if compact {
                    "/v1/responses/compact"
                } else {
                    "/v1/responses"
                },
                vec![],
            )
        }
        "claude" => {
            let dest = if matches!(path, "/v1/messages" | "/v1/messages/count_tokens") {
                path
            } else if matches!(format, Format::Chat | Format::Responses) {
                if format == Format::Chat {
                    body = chat::to_responses(&body)?;
                }
                body = anthropic::to_messages(&body, upstream_model, true)?;
                "/v1/messages"
            } else {
                return Err(AdapterError::Unsupported(
                    "this Claude subscription accepts Messages, token counting, Responses and Chat Completions",
                ));
            };
            (
                Source::Claude,
                dest,
                vec![
                    ("anthropic-version", "2023-06-01"),
                    ("anthropic-beta", "oauth-2025-04-20"),
                ],
            )
        }
        "antigravity" => {
            if format == Format::Native {
                return Err(AdapterError::Unsupported(
                    "this Antigravity subscription accepts Responses and Chat Completions",
                ));
            }
            if format == Format::Chat {
                body = chat::to_responses(&body)?;
            }
            // The upstream call always streams; a nonstreaming caller gets the assembled reply.
            body = bochi_ai_antigravity::to_generate(&body, upstream_model, account)?;
            query = Some(bochi_ai_antigravity::STREAM_QUERY);
            (
                Source::Antigravity,
                bochi_ai_antigravity::STREAM_PATH,
                vec![("user-agent", bochi_ai_antigravity::USER_AGENT)],
            )
        }
        _ => return Err(AdapterError::Unsupported("unknown subscription adapter")),
    };
    body["model"] = json!(upstream_model);
    Ok(Prepared {
        path: upstream_path.into(),
        query,
        body,
        headers,
        reply: Reply {
            source,
            format,
            stream,
            usage,
            model: ModelName::new(upstream_model),
        },
    })
}
