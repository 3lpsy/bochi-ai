use super::error::Failure;
use axum::{
    body::{Body, Bytes, to_bytes},
    http::{HeaderMap, StatusCode},
};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::{Value, json};
use std::io;

pub const MAX_BODY: usize = 64 * 1024 * 1024;
const CREDENTIAL_MARKERS: [&str; 3] = ["-----BEGIN PRIVATE KEY-----", "Bearer sk-", "sk-proj-"];

struct CountingWriter(u64);
impl io::Write for CountingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len() as u64);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Counts serialized JSON byte length without allocating an intermediate buffer.
pub(crate) fn json_byte_len(value: &Value) -> u64 {
    let mut w = CountingWriter(0);
    let _ = serde_json::to_writer(&mut w, value);
    w.0
}

/// Scans JSON keys and string values in place for exposed credentials without serializing.
pub(crate) fn is_json_credential_exposed(value: &Value) -> bool {
    match value {
        Value::String(s) => CREDENTIAL_MARKERS.iter().any(|p| s.contains(p)),
        Value::Array(items) => items.iter().any(is_json_credential_exposed),
        Value::Object(fields) => fields.iter().any(|(k, v)| {
            CREDENTIAL_MARKERS.iter().any(|p| k.contains(p)) || is_json_credential_exposed(v)
        }),
        _ => false,
    }
}

pub(crate) enum Payload {
    Empty,
    Json(Value),
    Raw(Bytes, String),
    Form(super::multipart::Form),
}

impl Payload {
    #[cfg(test)]
    pub(crate) fn json(value: Value) -> Self {
        Self::Json(value)
    }

    pub async fn read(body: Body, headers: &HeaderMap) -> Result<(Self, Bytes), Failure> {
        let bytes = to_bytes(body, MAX_BODY).await.map_err(|_| {
            Failure::Reject(StatusCode::PAYLOAD_TOO_LARGE, "request exceeds 64 MiB")
        })?;
        if bytes.is_empty() {
            return Ok((Self::Empty, bytes));
        }
        let mime = headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream");
        let media = mime
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if media == "multipart/form-data" {
            let form = super::multipart::Form::read(bytes.clone(), mime).await?;
            return Ok((Self::Form(form), bytes));
        }
        if media == "application/json" {
            let v: Value = serde_json::from_slice(&bytes)
                .map_err(|_| Failure::invalid("invalid JSON request"))?;
            if !v.is_object() {
                return Err(Failure::invalid("expected an object"));
            }
            Ok((Self::Json(v), bytes))
        } else {
            Ok((Self::Raw(bytes.clone(), mime.to_owned()), bytes))
        }
    }

    pub fn model(&self) -> Option<&str> {
        match self {
            Self::Json(v) => v.get("model")?.as_str(),
            Self::Form(f) => f.model(),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn size(&self) -> u64 {
        match self {
            Self::Empty => 0,
            Self::Form(f) => f.size(),
            Self::Raw(b, _) => b.len() as u64,
            Self::Json(v) => json_byte_len(v),
        }
    }

    pub fn is_remote_state_required(&self) -> bool {
        match self {
            Self::Json(value) => crate::remote_resources::is_remote_state_required(value),
            Self::Form(form) => form.is_remote_state_required(),
            _ => false,
        }
    }

    /// An upper bound on prompt tokens clamped to the model limit; upstream enforces exact tokens.
    pub fn input_bound(&self, path: &str, limit: u32) -> u64 {
        let max = u64::from(limit);
        if !bochi_ai_route_catalog::is_inference(path) {
            return 0;
        }
        match self {
            Self::Form(_) => crate::external_input::INLINE_IMAGE_TOKENS.min(max),
            Self::Json(value) => {
                if self.is_remote_state_required() || crate::external_input::is_external(value) {
                    return max;
                }
                crate::external_input::estimated_input_tokens(value)
                    .saturating_add(32)
                    .saturating_add(crate::external_input::tool_allowance(value))
                    .min(max)
            }
            _ => max,
        }
    }

    pub fn validate_media(&self, path: &str) -> Result<(), Failure> {
        if !bochi_ai_route_catalog::is_inference(path) {
            return Ok(());
        }
        match self {
            Self::Json(_) => Ok(()),
            Self::Form(_)
                if matches!(
                    path,
                    "/v1/audio/transcriptions"
                        | "/v1/audio/translations"
                        | "/v1/images/edits"
                        | "/v1/images/variations"
                ) =>
            {
                Ok(())
            }
            _ => Err(Failure::Reject(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "invalid content type for the model endpoint",
            )),
        }
    }

    pub fn is_credential_exposed(&self) -> bool {
        match self {
            Self::Json(v) => is_json_credential_exposed(v),
            _ => false,
        }
    }

    pub fn prepare(
        &mut self,
        path: &str,
        model: &ModelDeploymentConfigData,
    ) -> Result<u64, Failure> {
        let max = u64::from(model.max_output_tokens);
        let inference = bochi_ai_route_catalog::is_inference(path);
        if let Self::Form(f) = self {
            if inference {
                f.set_model(&model.upstream_model);
                return Ok(max.min(crate::external_input::INLINE_IMAGE_TOKENS));
            }
            if f.model().is_some() {
                f.set_model(&model.upstream_model);
            }
            return Ok(0);
        }
        let Self::Json(v) = self else {
            return Ok(if inference { max } else { 0 });
        };
        if v.get("model").is_some() || inference && !path.starts_with("/v1beta/") {
            v["model"] = json!(model.upstream_model)
        }
        if !inference {
            return Ok(0);
        }
        if path.starts_with("/v1beta/models/") {
            return if path.ends_with(":generateContent") || path.ends_with(":streamGenerateContent")
            {
                crate::output_limits::gemini(v, max)
            } else if path.ends_with(":countTokens")
                || path.ends_with(":embedContent")
                || path.ends_with(":batchEmbedContents")
            {
                Ok(0)
            } else {
                Ok(max.min(crate::external_input::INLINE_IMAGE_TOKENS))
            };
        }
        let field = match path {
            "/v1/responses" => "max_output_tokens",
            "/v1/chat/completions" if v.get("max_tokens").is_none_or(Value::is_null) => {
                "max_completion_tokens"
            }
            "/v1/chat/completions" | "/v1/completions" | "/v1/messages" => "max_tokens",
            "/v1/embeddings"
            | "/v1/messages/count_tokens"
            | "/v1/responses/input_tokens"
            | "/v1/moderations"
            | "/v1/audio/speech" => {
                return Ok(0);
            }
            "/v1/images/generations" => {
                return Ok(max.min(crate::external_input::INLINE_IMAGE_TOKENS));
            }
            _ => return Ok(max),
        };
        if model.resource_team.is_none() && matches!(path, "/v1/responses" | "/v1/chat/completions")
        {
            v["store"] = json!(false)
        }
        let (count, total) = crate::output_limits::text_generation(v, path, max, field)?;
        if let Some(obj) = v.as_object_mut() {
            for k in [
                "max_tokens",
                "max_completion_tokens",
                "max_output_tokens",
                "n",
                "best_of",
            ] {
                if obj.get(k).is_some_and(Value::is_null) {
                    obj.remove(k);
                }
            }
        }
        v[field] = json!(count);
        if v["stream"] == true
            && path == "/v1/chat/completions"
            && v.get("stream_options")
                .is_some_and(|so| !so.is_null() && !so.is_object())
        {
            return Err(Failure::invalid("invalid stream options"));
        }
        Ok(total)
    }

    pub fn attach(&self, b: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Self::Empty => b,
            Self::Form(f) => b.multipart(f.build()),
            Self::Json(v) => b.json(v),
            Self::Raw(v, t) => b.header("content-type", t).body(v.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
