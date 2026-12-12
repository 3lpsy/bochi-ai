use crate::error::{Error, Result};
use serde_json::{Value, json};

/// Intermediate chunks may carry an empty or unspecified finish reason.
pub(crate) fn is_non_terminal_finish(finish: &str) -> bool {
    matches!(finish, "" | "FINISH_REASON_UNSPECIFIED")
}

/// How a Gemini `finishReason` ends a Responses reply: `None` is a normal completion,
/// `Some` the reason it is incomplete.
pub(crate) fn incomplete_reason(finish: &str) -> Result<Option<&'static str>> {
    match finish {
        "STOP" => Ok(None),
        "MAX_TOKENS" => Ok(Some("max_output_tokens")),
        "SAFETY"
        | "RECITATION"
        | "BLOCKLIST"
        | "PROHIBITED_CONTENT"
        | "SPII"
        | "LANGUAGE"
        | "IMAGE_SAFETY"
        | "IMAGE_PROHIBITED_CONTENT" => Ok(Some("content_filter")),
        _ => Err(Error::Upstream),
    }
}

/// Responses usage from Gemini's `usageMetadata`. Thinking tokens bill as output.
pub(crate) fn usage(meta: &Value) -> Value {
    let count = |camel: &str, snake: &str| {
        meta[camel]
            .as_u64()
            .or_else(|| meta[snake].as_u64())
            .unwrap_or(0)
    };
    let input = count("promptTokenCount", "prompt_token_count");
    let cached = count("cachedContentTokenCount", "cached_content_token_count");
    let reasoning = count("thoughtsTokenCount", "thoughts_token_count");
    let output = count("candidatesTokenCount", "candidates_token_count").saturating_add(reasoning);
    json!({
        "input_tokens": input,
        "output_tokens": output,
        "total_tokens": input.saturating_add(output),
        "input_tokens_details": {"cached_tokens": cached},
        "output_tokens_details": {"reasoning_tokens": reasoning},
    })
}
