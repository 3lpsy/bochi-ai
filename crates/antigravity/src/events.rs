use crate::{
    error::{Error, Result},
    outcome::{incomplete_reason, is_non_terminal_finish, usage},
};
use serde_json::{Value, json};

const LIMIT: usize = 16 * 1024 * 1024;

/// Turns the chunks of one `streamGenerateContent` reply into Responses events.
#[derive(Default)]
pub struct Events {
    response: Value,
    fallback_model: Option<String>,
    has_model_version: bool,
    items: Vec<Value>,
    /// The message item still receiving text.
    open: Option<usize>,
    finish: Option<String>,
    seq: u64,
    size: usize,
    done: bool,
}

impl Events {
    /// Seeds the fallback model name used when upstream chunks omit `modelVersion`.
    pub fn with_model(model: impl Into<String>) -> Self {
        let model = model.into();
        Self {
            fallback_model: (!model.is_empty()).then_some(model),
            ..Self::default()
        }
    }

    pub fn feed(&mut self, chunk: Value) -> Result<Vec<Value>> {
        if self.done {
            return Ok(vec![]);
        }
        if chunk.get("error").is_some_and(|e| !e.is_null()) {
            return Err(Error::Upstream);
        }
        let reply = chunk.get("response").unwrap_or(&chunk);
        if !reply.is_object() {
            return Err(Error::Upstream);
        }
        let mut out = vec![];
        let model_version = reply["modelVersion"].as_str().filter(|m| !m.is_empty());
        if self.response.is_null() {
            let id = match reply["responseId"].as_str().filter(|id| !id.is_empty()) {
                Some(id) => id.to_owned(),
                None => format!("resp_{}", uuid::Uuid::new_v4().simple()),
            };
            let model = model_version
                .map(|m| {
                    self.has_model_version = true;
                    json!(m)
                })
                .or_else(|| self.fallback_model.as_deref().map(|m| json!(m)))
                .unwrap_or(Value::Null);
            self.response = json!({"id":id,"model":model,"object":"response",
                "created_at":chrono::Utc::now().timestamp(),"status":"in_progress","output":[],
                "usage":usage(&Value::Null)});
            out.push(json!({"type":"response.created","response":self.response}));
        } else if !self.has_model_version
            && let Some(model) = model_version
        {
            self.response["model"] = json!(model);
            self.has_model_version = true;
        }
        let candidate = &reply["candidates"][0];
        for part in candidate["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            self.part(part, &mut out)?;
        }
        if let Some(reason) = candidate["finishReason"]
            .as_str()
            .filter(|r| !is_non_terminal_finish(r))
        {
            self.finish = Some(reason.to_owned());
        }
        let meta = reply
            .get("usageMetadata")
            .or_else(|| reply.get("usage_metadata"))
            .filter(|m| m.is_object());
        if let Some(meta) = meta {
            self.response["usage"] = usage(meta);
        }
        // The finish reason and the final usage can come in separate chunks; wait for both.
        if self.finish.is_some() && meta.is_some() {
            self.complete(&mut out)?;
        }
        self.number(&mut out);
        Ok(out)
    }

    /// Settles a stream that ended: a reply with a finish reason completes, any other fails.
    pub fn finish(&mut self) -> Result<Vec<Value>> {
        if self.done {
            return Ok(vec![]);
        }
        let mut out = vec![];
        self.complete(&mut out)?;
        self.number(&mut out);
        Ok(out)
    }

    fn number(&mut self, out: &mut [Value]) {
        for event in out {
            event["sequence_number"] = json!(self.seq);
            self.seq += 1;
        }
    }

    fn grow(&mut self, bytes: usize) -> Result<()> {
        self.size = self.size.saturating_add(bytes);
        if self.size > LIMIT || self.items.len() >= 4096 {
            return Err(Error::Limit);
        }
        Ok(())
    }

    fn part(&mut self, part: &Value, out: &mut Vec<Value>) -> Result<()> {
        if part["thought"] == true {
            return Ok(());
        }
        if let Some(call) = part.get("functionCall").filter(|c| c.is_object()) {
            return self.call(call, out);
        }
        if part.get("inlineData").is_some() || part.get("inline_data").is_some() {
            return Err(Error::Unsupported(
                "translated reply contains an unsupported content part",
            ));
        }
        match part["text"].as_str() {
            Some(text) if !text.is_empty() => self.text(text, out),
            // A part may carry only a thought signature.
            _ => Ok(()),
        }
    }

    fn text(&mut self, text: &str, out: &mut Vec<Value>) -> Result<()> {
        self.grow(text.len())?;
        let id = self.response["id"].as_str().unwrap_or_default().to_owned();
        let index = match self.open {
            Some(index) => index,
            None => {
                let index = self.items.len();
                let mut item = json!({"type":"message","id":format!("{id}_m{index}"),
                    "role":"assistant","status":"in_progress","content":[]});
                out.push(
                    json!({"type":"response.output_item.added","output_index":index,"item":item}),
                );
                let part = json!({"type":"output_text","text":"","annotations":[]});
                out.push(
                    json!({"type":"response.content_part.added","output_index":index,
                    "item_id":item["id"],"content_index":0,"part":part}),
                );
                item["content"] = json!([part]);
                self.items.push(item);
                self.open = Some(index);
                index
            }
        };
        let item = &mut self.items[index];
        out.push(
            json!({"type":"response.output_text.delta","output_index":index,
            "item_id":item["id"],"content_index":0,"delta":text}),
        );
        if let Value::String(whole) = &mut item["content"][0]["text"] {
            whole.push_str(text);
        }
        Ok(())
    }

    fn close(&mut self, out: &mut Vec<Value>) {
        let Some(index) = self.open.take() else {
            return;
        };
        let item = &mut self.items[index];
        out.push(
            json!({"type":"response.output_text.done","output_index":index,
            "item_id":item["id"],"content_index":0,"text":item["content"][0]["text"]}),
        );
        out.push(
            json!({"type":"response.content_part.done","output_index":index,
            "item_id":item["id"],"content_index":0,"part":item["content"][0]}),
        );
        item["status"] = json!("completed");
        out.push(json!({"type":"response.output_item.done","output_index":index,"item":item}));
    }

    // Gemini sends a call whole, so its arguments are one delta.
    fn call(&mut self, call: &Value, out: &mut Vec<Value>) -> Result<()> {
        self.close(out);
        let name = call["name"].as_str().ok_or(Error::Upstream)?;
        let arguments = match call.get("args").filter(|a| !a.is_null()) {
            Some(args) if args.is_object() => args.to_string(),
            Some(_) => return Err(Error::Upstream),
            None => "{}".to_owned(),
        };
        self.grow(arguments.len())?;
        let index = self.items.len();
        let id = self.response["id"].as_str().unwrap_or_default();
        let call_id = match call["id"].as_str().filter(|id| !id.is_empty()) {
            Some(id) => id.to_owned(),
            None => format!("call_{}", uuid::Uuid::new_v4().simple()),
        };
        let mut item = json!({"type":"function_call","id":format!("{id}_f{index}"),
            "call_id":call_id,"name":name,"status":"in_progress","arguments":""});
        out.push(json!({"type":"response.output_item.added","output_index":index,"item":item}));
        out.push(
            json!({"type":"response.function_call_arguments.delta","output_index":index,
            "item_id":item["id"],"delta":arguments}),
        );
        out.push(
            json!({"type":"response.function_call_arguments.done","output_index":index,
            "item_id":item["id"],"arguments":arguments}),
        );
        item["arguments"] = json!(arguments);
        item["status"] = json!("completed");
        out.push(json!({"type":"response.output_item.done","output_index":index,"item":item}));
        self.items.push(item);
        Ok(())
    }

    fn complete(&mut self, out: &mut Vec<Value>) -> Result<()> {
        let finish = self.finish.as_deref().ok_or(Error::Upstream)?;
        if self.response.is_null() {
            return Err(Error::Upstream);
        }
        let reason = incomplete_reason(finish)?;
        self.close(out);
        self.response["output"] = Value::Array(std::mem::take(&mut self.items));
        let status = match reason {
            Some(reason) => {
                self.response["incomplete_details"] = json!({"reason":reason});
                "incomplete"
            }
            None => "completed",
        };
        self.response["status"] = json!(status);
        out.push(json!({"type":format!("response.{status}"),"response":self.response}));
        self.done = true;
        Ok(())
    }
}
