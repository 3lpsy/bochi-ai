use crate::error::{AdapterError, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn chat_usage(v: &Value) -> Value {
    let input = v["input_tokens"].as_u64().unwrap_or(0);
    let output = v["output_tokens"].as_u64().unwrap_or(0);
    let cached = v
        .pointer("/input_tokens_details/cached_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    json!({"prompt_tokens":input,"completion_tokens":output,"total_tokens":input.saturating_add(output),
        "prompt_tokens_details":{"cached_tokens":cached}})
}
fn finish(resp: &Value) -> &'static str {
    if resp["status"] == "incomplete" {
        if resp
            .pointer("/incomplete_details/reason")
            .is_some_and(|v| *v == "content_filter")
        {
            "content_filter"
        } else {
            "length"
        }
    } else if resp["output"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|r| r["type"] == "function_call"))
    {
        "tool_calls"
    } else {
        "stop"
    }
}
fn message(resp: &Value) -> Result<Value> {
    let mut text = String::new();
    let mut refusal = String::new();
    let mut tools = vec![];
    for row in resp["output"].as_array().ok_or(AdapterError::Upstream)? {
        match row["type"].as_str(){
            Some("function_call")=>tools.push(json!({"id":row["call_id"],"type":"function","function":{"name":row["name"],"arguments":row["arguments"]}})),
            Some("message")=>for part in row["content"].as_array().ok_or(AdapterError::Upstream)?{
                match part["type"].as_str(){
                    Some("output_text")=>text.push_str(part["text"].as_str().ok_or(AdapterError::Upstream)?),
                    Some("refusal")=>refusal.push_str(part["refusal"].as_str().ok_or(AdapterError::Upstream)?),
                    _=>return Err(AdapterError::Upstream)
                }
            },
            Some("reasoning")=>{},_=>return Err(AdapterError::Upstream)
        }
    }
    let mut msg = json!({"role":"assistant","content":if text.is_empty() && !tools.is_empty(){Value::Null}else{json!(text)}});
    if !refusal.is_empty() {
        msg["refusal"] = json!(refusal);
    }
    if !tools.is_empty() {
        msg["tool_calls"] = json!(tools);
    }
    Ok(msg)
}
pub(crate) fn chat_response(resp: &Value) -> Result<Value> {
    Ok(
        json!({"id":resp["id"],"object":"chat.completion","created":resp["created_at"],"model":resp["model"],
        "choices":[{"index":0,"message":message(resp)?,"finish_reason":finish(resp)}],"usage":chat_usage(&resp["usage"])}),
    )
}

#[derive(Default)]
pub(crate) struct Chat {
    id: Value,
    model: Value,
    created: Value,
    tools: BTreeMap<u64, usize>,
}
impl Chat {
    fn chunk(&self, delta: Value, reason: Value) -> Value {
        json!({"id":self.id,"object":"chat.completion.chunk","created":self.created,"model":self.model,
            "choices":[{"index":0,"delta":delta,"finish_reason":reason}]})
    }
    pub fn emit(&mut self, event: &Value, usage: bool) -> Result<Vec<Value>> {
        let mut out = vec![];
        let ix = event["output_index"].as_u64().unwrap_or(0);
        match event["type"].as_str() {
            Some("response.created") => {
                let r = &event["response"];
                self.id = r["id"].clone();
                self.model = r["model"].clone();
                self.created = r["created_at"].clone();
                out.push(self.chunk(json!({"role":"assistant","content":""}), Value::Null));
            }
            Some("response.output_text.delta") => {
                out.push(self.chunk(json!({"content":event["delta"]}), Value::Null))
            }
            Some("response.refusal.delta") => {
                out.push(self.chunk(json!({"refusal":event["delta"]}), Value::Null))
            }
            Some("response.output_item.added") if event["item"]["type"] == "function_call" => {
                let id = self.tools.len();
                self.tools.insert(ix, id);
                let f = &event["item"];
                out.push(self.chunk(json!({"tool_calls":[{"index":id,"type":"function","id":f["call_id"],"function":{"name":f["name"],"arguments":""}}]}),Value::Null));
            }
            Some("response.function_call_arguments.delta") => {
                let id = self.tools.get(&ix).ok_or(AdapterError::Upstream)?;
                out.push(self.chunk(
                    json!({"tool_calls":[{"index":id,"function":{"arguments":event["delta"]}}]}),
                    Value::Null,
                ));
            }
            Some("response.completed" | "response.incomplete") => {
                let r = &event["response"];
                out.push(self.chunk(json!({}), json!(finish(r))));
                if usage {
                    let mut entry = self.chunk(Value::Null, Value::Null);
                    entry["choices"] = json!([]);
                    entry["usage"] = chat_usage(&r["usage"]);
                    out.push(entry);
                }
            }
            Some("error" | "response.failed") | None => return Err(AdapterError::Upstream),
            _ => {}
        }
        Ok(out)
    }
}
