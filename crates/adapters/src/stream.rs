use crate::{
    claude_events::Events,
    error::{AdapterError, Result},
    output::{Chat, chat_response},
    request::{Format, Reply, Source},
};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use serde_json::Value;
use std::collections::BTreeMap;

const LIMIT: usize = 16 * 1024 * 1024;
const DRAIN_BYTES: usize = 4096;
const DRAIN_CHUNKS: usize = 4;

#[derive(Default)]
struct Sse {
    line: Vec<u8>,
    data: Vec<u8>,
    after_cr: bool,
}
impl Sse {
    fn byte(&mut self, b: u8) -> Result<Option<Vec<u8>>> {
        if self.after_cr && b == b'\n' {
            self.after_cr = false;
            return Ok(None);
        }
        self.after_cr = b == b'\r';
        if !self.after_cr && b != b'\n' {
            if self.data.len() + self.line.len() >= LIMIT {
                return Err(AdapterError::Limit);
            }
            self.line.push(b);
            return Ok(None);
        }
        let line = &self.line;
        if line.is_empty() {
            self.line.clear();
            return Ok(if self.data.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut self.data))
            });
        }
        if let Some(value) = line.strip_prefix(b"data:") {
            if !self.data.is_empty() {
                self.data.push(b'\n');
            }
            self.data
                .extend_from_slice(value.strip_prefix(b" ").unwrap_or(value));
        }
        self.line.clear();
        Ok(None)
    }
}

struct Conversion {
    reply: Reply,
    antigravity: bochi_ai_antigravity::Events,
    claude: Events,
    chat: Chat,
    done: bool,
    items: BTreeMap<u64, Value>,
    retained: usize,
}
impl Conversion {
    fn handle(&mut self, bytes: Vec<u8>) -> Result<Vec<Bytes>> {
        if bytes == b"[DONE]" {
            return Err(AdapterError::Upstream);
        }
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| AdapterError::Upstream)?;
        let decoded = match self.reply.source {
            Source::Claude => self.claude.feed(v)?,
            Source::Antigravity => self.antigravity.feed(v)?,
            Source::Codex => vec![v],
        };
        self.emit(decoded, bytes.len())
    }

    /// The events a provider without a terminal event owes once its stream has ended.
    fn end(&mut self) -> Result<Vec<Bytes>> {
        if self.reply.source != Source::Antigravity {
            return Err(AdapterError::Upstream);
        }
        let decoded = self.antigravity.finish()?;
        self.emit(decoded, 0)
    }

    fn emit(&mut self, decoded: Vec<Value>, frame: usize) -> Result<Vec<Bytes>> {
        let mut output = vec![];
        for mut e in decoded {
            let kind = e["type"].as_str().ok_or(AdapterError::Upstream)?.to_owned();
            if matches!(kind.as_str(), "error" | "response.failed") {
                return Err(AdapterError::Upstream);
            }
            if self.reply.source == Source::Codex && kind == "response.output_item.done" {
                let index = e["output_index"]
                    .as_u64()
                    .filter(|i| *i < 4096)
                    .ok_or(AdapterError::Upstream)?;
                self.retained = self.retained.saturating_add(frame);
                if self.retained > LIMIT {
                    return Err(AdapterError::Limit);
                }
                self.items.insert(index, e["item"].take());
            }
            if matches!(kind.as_str(), "response.completed" | "response.incomplete") {
                self.done = true;
                if e["response"]["output"].as_array().is_none_or(Vec::is_empty)
                    && !self.items.is_empty()
                {
                    e["response"]["output"] =
                        Value::Array(std::mem::take(&mut self.items).into_values().collect());
                }
            }
            let events = match (self.reply.format, self.reply.stream) {
                (Format::Chat, true) => self.chat.emit(&e, self.reply.usage)?,
                (Format::Chat, false) if self.done => vec![chat_response(&e["response"])?],
                (Format::Responses, true) => vec![e],
                (Format::Responses, false) if self.done => vec![e["response"].take()],
                _ => vec![],
            };
            for v in events {
                let encoded = serde_json::to_string(&v).map_err(|_| AdapterError::Upstream)?;
                output.push(if !self.reply.stream {
                    Bytes::from(encoded)
                } else if self.reply.format == Format::Responses {
                    let name = v["type"].as_str().ok_or(AdapterError::Upstream)?;
                    Bytes::from(format!("event: {name}\ndata: {encoded}\n\n"))
                } else {
                    Bytes::from(format!("data: {encoded}\n\n"))
                });
            }
            if self.done && self.reply.stream && self.reply.format == Format::Chat {
                output.push(Bytes::from_static(b"data: [DONE]\n\n"));
            }
        }
        Ok(output)
    }
}

/// Translate complete SSE events as they arrive. A truncated stream never synthesizes a successful completion.
pub fn translate<S, E>(reply: Reply, upstream: S) -> impl Stream<Item = Result<Bytes>> + Send
where
    S: Stream<Item = std::result::Result<Bytes, E>> + Send + 'static,
    E: Send + 'static,
{
    async_stream::try_stream! {
        futures_util::pin_mut!(upstream);
        let mut sse=Sse::default();
        let mut converter = Conversion {
            reply,
            antigravity: bochi_ai_antigravity::Events::with_model(reply.model.as_str()),
            claude: Events::default(),
            chat: Chat::default(),
            done: false,
            items: BTreeMap::new(),
            retained: 0,
        };
        while let Some(chunk)=upstream.next().await {
            let chunk=chunk.map_err(|_|AdapterError::Upstream)?;
            if reply.is_passthrough(){yield chunk;continue;}
            for byte in chunk.iter().copied(){
                if let Some(frame)=sse.byte(byte)? {
                    for transformed in converter.handle(frame)?{yield transformed;}
                    if converter.done {
                        // Drain a small trailing budget so hyper can observe EOF and reuse keep-alive.
                        let mut drained = 0usize;
                        for _ in 0..DRAIN_CHUNKS {
                            match upstream.next().await {
                                Some(Ok(trailing)) => {
                                    drained = drained.saturating_add(trailing.len());
                                    if drained >= DRAIN_BYTES {
                                        break;
                                    }
                                }
                                Some(Err(_)) | None => break,
                            }
                        }
                        return;
                    }
                }
            }
        }
        if !reply.is_passthrough(){
            for transformed in converter.end()?{yield transformed;}
        }
    }
}
