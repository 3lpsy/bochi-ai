use crate::error::{AdapterError, Result};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Events {
    response: Value,
    items: BTreeMap<usize, (usize, Value)>,
    skipped: BTreeSet<usize>,
    seq: u64,
    stop: Option<String>,
    size: usize,
}
fn idx(v: &Value) -> Result<usize> {
    v["index"]
        .as_u64()
        .filter(|n| *n < 4096)
        .map(|n| n as usize)
        .ok_or(AdapterError::Upstream)
}
fn usage(v: &Value) -> Value {
    let count = |k: &str| v[k].as_u64().unwrap_or(0);
    let cached = count("cache_read_input_tokens");
    let input = count("input_tokens")
        .saturating_add(cached)
        .saturating_add(count("cache_creation_input_tokens"));
    let output = count("output_tokens");
    json!({"input_tokens":input,"output_tokens":output,"total_tokens":input.saturating_add(output),"input_tokens_details":{"cached_tokens":cached}})
}
impl Events {
    pub fn feed(&mut self, data: Value) -> Result<Vec<Value>> {
        let mut out = vec![];
        match data["type"].as_str() {
            Some("ping") => {}
            Some("message_start") => {
                let m = &data["message"];
                let id = m["id"].as_str().ok_or(AdapterError::Upstream)?;
                self.response = json!({"id":id,"model":m["model"],"object":"response","created_at":chrono::Utc::now().timestamp(),
                    "status":"in_progress","output":[],"usage":usage(&m["usage"])});
                out.push(json!({"type":"response.created","response":self.response}));
            }
            Some("content_block_start") => {
                let i = idx(&data)?;
                let b = &data["content_block"];
                let id = self.response["id"].as_str().ok_or(AdapterError::Upstream)?;
                if self.items.contains_key(&i) || self.skipped.contains(&i) {
                    return Err(AdapterError::Upstream);
                }
                let out_idx = self.items.len();
                let mut item = match b["type"].as_str() {
                    Some("thinking" | "redacted_thinking") => {
                        self.skipped.insert(i);
                        return Ok(vec![]);
                    }
                    Some("text") => {
                        json!({"type":"message","id":format!("{id}_m{out_idx}"),"role":"assistant","status":"in_progress","content":[]})
                    }
                    Some("tool_use") => {
                        json!({"type":"function_call","id":format!("{id}_f{out_idx}"),"call_id":b["id"],"name":b["name"],"status":"in_progress","arguments":""})
                    }
                    _ => {
                        return Err(AdapterError::Unsupported(
                            "translated reply contains an unsupported content block",
                        ));
                    }
                };
                out.push(
                    json!({"type":"response.output_item.added","output_index":out_idx,"item":item}),
                );
                if item["type"] == "message" {
                    let part = json!({"type":"output_text","text":"","annotations":[]});
                    out.push(json!({"type":"response.content_part.added","output_index":out_idx,"item_id":item["id"],"content_index":0,"part":part}));
                    item["content"] = json!([part]);
                }
                self.items.insert(i, (out_idx, item));
            }
            Some("content_block_delta") => {
                let i = idx(&data)?;
                let d = &data["delta"];
                let delta_kind = d["type"].as_str();
                if self.skipped.contains(&i) {
                    return if matches!(
                        delta_kind,
                        Some("thinking_delta" | "signature_delta" | "citations_delta")
                    ) {
                        Ok(vec![])
                    } else {
                        Err(AdapterError::Upstream)
                    };
                }
                let (out_idx, item) = self.items.get_mut(&i).ok_or(AdapterError::Upstream)?;
                let out_idx = *out_idx;
                if matches!(delta_kind, Some("citations_delta")) && item["type"] == "message" {
                    return Ok(vec![]);
                }
                let (kind, key) = match delta_kind {
                    Some("text_delta") if item["type"] == "message" => {
                        ("response.output_text.delta", "text")
                    }
                    Some("input_json_delta") if item["type"] == "function_call" => {
                        ("response.function_call_arguments.delta", "partial_json")
                    }
                    _ => return Err(AdapterError::Upstream),
                };
                let s = d[key].as_str().ok_or(AdapterError::Upstream)?;
                self.size = self.size.saturating_add(s.len());
                if self.size > 16 * 1024 * 1024 {
                    return Err(AdapterError::Limit);
                }
                let mut e =
                    json!({"type":kind,"output_index":out_idx,"item_id":item["id"],"delta":s});
                let target = if key == "text" {
                    e["content_index"] = json!(0);
                    &mut item["content"][0]["text"]
                } else {
                    &mut item["arguments"]
                };
                if let Value::String(t) = target {
                    t.push_str(s);
                } else {
                    return Err(AdapterError::Upstream);
                }
                out.push(e);
            }
            Some("content_block_stop") => {
                let i = idx(&data)?;
                if self.skipped.remove(&i) {
                    return Ok(vec![]);
                }
                let (out_idx, item) = self.items.get_mut(&i).ok_or(AdapterError::Upstream)?;
                let out_idx = *out_idx;
                if item["type"] == "message" {
                    out.push(json!({"type":"response.output_text.done","output_index":out_idx,"item_id":item["id"],"content_index":0,"text":item["content"][0]["text"]}));
                    out.push(json!({"type":"response.content_part.done","output_index":out_idx,"item_id":item["id"],"content_index":0,"part":item["content"][0]}));
                } else {
                    if item["arguments"] == "" {
                        item["arguments"] = json!("{}");
                        out.push(json!({"type":"response.function_call_arguments.delta","output_index":out_idx,"item_id":item["id"],"delta":"{}"}));
                    }
                    out.push(json!({"type":"response.function_call_arguments.done","output_index":out_idx,"item_id":item["id"],"arguments":item["arguments"]}));
                }
                item["status"] = json!("completed");
                out.push(
                    json!({"type":"response.output_item.done","output_index":out_idx,"item":item}),
                );
            }
            Some("message_delta") => {
                self.stop = data
                    .pointer("/delta/stop_reason")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let Some(n) = data.pointer("/usage/output_tokens").and_then(Value::as_u64) {
                    let u = &mut self.response["usage"];
                    u["output_tokens"] = json!(n);
                    u["total_tokens"] =
                        json!(n.saturating_add(u["input_tokens"].as_u64().unwrap_or(0)));
                }
            }
            Some("message_stop") => {
                if self.response.is_null()
                    || !self.skipped.is_empty()
                    || self.items.values().any(|(_, v)| v["status"] != "completed")
                {
                    return Err(AdapterError::Upstream);
                }
                self.response["output"] = Value::Array(
                    std::mem::take(&mut self.items)
                        .into_values()
                        .map(|(_, v)| v)
                        .collect(),
                );
                let reason = match self.stop.as_deref() {
                    Some("max_tokens" | "model_context_window_exceeded") => {
                        Some("max_output_tokens")
                    }
                    Some("refusal") => Some("content_filter"),
                    Some("end_turn" | "tool_use" | "stop_sequence") => None,
                    _ => return Err(AdapterError::Upstream),
                };
                let status = if let Some(reason) = reason {
                    self.response["incomplete_details"] = json!({"reason":reason});
                    "incomplete"
                } else {
                    "completed"
                };
                self.response["status"] = json!(status);
                out.push(json!({"type":format!("response.{status}"),"response":self.response}));
            }
            Some("error") | None => return Err(AdapterError::Upstream),
            _ => {
                return Err(AdapterError::Unsupported(
                    "translated reply contains an unsupported event",
                ));
            }
        }
        for event in &mut out {
            event["sequence_number"] = json!(self.seq);
            self.seq += 1;
        }
        Ok(out)
    }
}
