use crate::observation::Tokens;
use serde_json::Value;
use std::time::Instant;

const MAX_EVENT: usize = 16 * 1024 * 1024;
const MAX_JSON: usize = 16 * 1024 * 1024;

pub(super) struct Reading {
    pub tokens: Tokens,
    pub failed: bool,
    /// When the first event carrying output arrived; streams only.
    pub first_token: Option<Instant>,
    terminal: bool,
    require_terminal: bool,
    sse: bool,
    json: bool,
    line: Vec<u8>,
    frame: Vec<u8>,
    event: Vec<u8>,
    oversized: bool,
    after_cr: bool,
}
fn is_json_media_type(mime: &str) -> bool {
    let media = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    media == "application/json" || media == "text/json" || media.ends_with("+json")
}

impl Reading {
    pub fn new(mime: &str, path: &str, compressed: bool) -> Self {
        let sse = !compressed
            && mime
                .split(';')
                .next()
                .is_some_and(|m| m.trim().eq_ignore_ascii_case("text/event-stream"));
        let require_terminal = sse
            && (matches!(
                path,
                "/v1/responses" | "/v1/messages" | "/v1/chat/completions" | "/v1/completions"
            ) || path.ends_with(":streamGenerateContent"));
        Self {
            tokens: Tokens::default(),
            terminal: false,
            failed: false,
            first_token: None,
            require_terminal,
            sse,
            json: !compressed && is_json_media_type(mime),
            line: vec![],
            frame: vec![],
            event: vec![],
            oversized: false,
            after_cr: false,
        }
    }
    pub fn chunk(&mut self, bytes: &[u8]) {
        if !self.sse {
            if self.json && !self.oversized {
                if self.frame.len() + bytes.len() > MAX_JSON {
                    self.oversized = true;
                    self.frame.clear();
                } else {
                    self.frame.extend_from_slice(bytes);
                }
            }
            return;
        }
        for part in bytes.split_inclusive(|&c| matches!(c, b'\n' | b'\r')) {
            if self.after_cr && part == b"\n" {
                self.after_cr = false;
                continue;
            }
            self.after_cr = part.ends_with(b"\r");
            // Track line boundaries even when an oversized event cannot be inspected.
            let complete = self.after_cr || part.ends_with(b"\n");
            let text = if complete {
                &part[..part.len() - 1]
            } else {
                part
            };
            if self.line.len() + text.len() <= MAX_EVENT {
                self.line.extend_from_slice(text);
            } else {
                self.oversized = true;
                self.line.truncate(1);
                if self.line.is_empty() {
                    self.line.push(b'_');
                }
            }
            if !complete {
                continue;
            }
            self.finish_line();
        }
    }
    fn finish_line(&mut self) {
        let line = &self.line;
        if line.is_empty() {
            self.observe();
            self.frame.clear();
            self.event.clear();
            self.oversized = false;
        } else if let Some(data) = line.strip_prefix(b"data:") {
            if self.frame.len() + data.len() + 1 > MAX_EVENT {
                self.oversized = true;
            }
            if !self.oversized {
                if !self.frame.is_empty() {
                    self.frame.push(b'\n');
                }
                self.frame
                    .extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
            }
        } else if let Some(name) = line.strip_prefix(b"event:")
            && name.len() < 100
        {
            self.event = name.strip_prefix(b" ").unwrap_or(name).to_vec();
        }
        self.line.clear();
    }
    fn observe(&mut self) {
        let value = if self.oversized {
            None
        } else {
            serde_json::from_slice::<Value>(&self.frame).ok()
        };
        if let Some(v) = &value {
            self.tokens.inspect(v);
        }
        let kind = value
            .as_ref()
            .and_then(|v| v["type"].as_str())
            .or_else(|| std::str::from_utf8(&self.event).ok());
        if self.first_token.is_none() && value.as_ref().is_some_and(|v| carries_output(v, kind)) {
            self.first_token = Some(Instant::now());
        }
        self.failed |= matches!(kind, Some("error" | "response.failed"))
            || value.as_ref().is_some_and(|v| !v["error"].is_null());
        let gemini = value.as_ref().map(|v| v.get("response").unwrap_or(v));
        self.terminal |= self.frame == b"[DONE]"
            || matches!(
                kind,
                Some("response.completed" | "response.incomplete" | "message_stop")
            )
            || gemini.is_some_and(|v| {
                v["candidates"].as_array().is_some_and(|c| {
                    c.iter()
                        .any(|x| x["finishReason"].is_string() || x["finish_reason"].is_string())
                })
            });
    }
    pub fn is_terminal(&self) -> bool {
        self.terminal && !self.failed
    }
    pub fn end(&mut self) -> bool {
        if self.sse {
            if !self.line.is_empty() {
                self.finish_line();
            }
            if !self.frame.is_empty() || !self.event.is_empty() {
                self.observe();
                self.frame.clear();
                self.event.clear();
                self.oversized = false;
            }
        } else if self.json && !self.oversized {
            match serde_json::from_slice::<Value>(&self.frame) {
                Ok(v) => {
                    self.tokens.inspect(&v);
                    self.failed |= !v["error"].is_null() || v["status"] == "failed";
                }
                Err(_) => self.failed = true,
            }
        }
        !self.failed && (!self.require_terminal || self.terminal)
    }
}

/// An event with generated output: a Responses or Messages delta, a chat delta or a Gemini candidate.
fn carries_output(v: &Value, kind: Option<&str>) -> bool {
    let gemini = v.get("response").unwrap_or(v);
    kind.is_some_and(|k| {
        k == "content_block_delta" || k.starts_with("response.") && k.ends_with(".delta")
    }) || v["choices"].as_array().is_some_and(|c| {
        c.iter().any(|x| {
            x["delta"]["content"]
                .as_str()
                .is_some_and(|t| !t.is_empty())
                || x["delta"]["tool_calls"].is_array()
                || x["text"].as_str().is_some_and(|t| !t.is_empty())
        })
    }) || gemini["candidates"]
        .as_array()
        .is_some_and(|c| !c.is_empty())
}
