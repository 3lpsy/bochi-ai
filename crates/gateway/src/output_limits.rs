use crate::Failure;
use serde_json::{Map, Value, json};

fn count(value: Option<&Value>, default: u64, max: u64) -> Result<u64, Failure> {
    match value {
        None | Some(Value::Null) => Some(default),
        Some(v) => v.as_u64(),
    }
    .filter(|n| *n > 0 && *n <= max)
    .ok_or(Failure::invalid(
        "output count or token limit outside allowed range",
    ))
}

fn canonical<'a>(
    object: &'a mut Map<String, Value>,
    name: &str,
    alternate: &str,
) -> Result<Option<&'a Value>, Failure> {
    if object.get(name).is_some_and(Value::is_null) {
        object.remove(name);
    }
    if let Some(value) = object.remove(alternate).filter(|v| !v.is_null())
        && object.insert(name.to_owned(), value).is_some()
    {
        return Err(Failure::invalid("duplicate generation setting"));
    }
    Ok(object.get(name))
}

pub(crate) fn gemini(body: &mut Value, max: u64) -> Result<u64, Failure> {
    let request = body
        .as_object_mut()
        .ok_or(Failure::invalid("invalid Gemini request"))?;
    canonical(request, "generationConfig", "generation_config")?;
    let config = request
        .entry("generationConfig")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(Failure::invalid("invalid generation configuration"))?;
    let tokens = count(
        canonical(config, "maxOutputTokens", "max_output_tokens")?,
        max,
        max,
    )?;
    let candidates = count(
        canonical(config, "candidateCount", "candidate_count")?,
        1,
        128,
    )?;
    config.insert("maxOutputTokens".into(), json!(tokens));
    Ok(tokens * candidates)
}

pub(crate) fn text_generation(
    body: &Value,
    path: &str,
    max: u64,
    cap: &str,
) -> Result<(u64, u64), Failure> {
    if path == "/v1/chat/completions"
        && body.get("max_tokens").is_some_and(|v| !v.is_null())
        && body
            .get("max_completion_tokens")
            .is_some_and(|v| !v.is_null())
    {
        return Err(Failure::invalid("supply only one output token limit"));
    }
    let tokens = count(body.get(cap), max, max)?;
    let n = count(body.get("n"), 1, 128)?;
    let mut outputs = n;
    if path == "/v1/completions" {
        outputs = count(body.get("best_of"), n, 128)?;
        if outputs < n {
            return Err(Failure::invalid("best_of must cover the requested outputs"));
        }
        if let Some(prompts) = body["prompt"].as_array() {
            // An array of token IDs is one prompt. Strings and arrays of token IDs are batches.
            let batch = if prompts.is_empty() {
                return Err(Failure::invalid("completion prompt list is empty"));
            } else if prompts.iter().all(Value::is_u64) {
                1
            } else if prompts.iter().all(Value::is_string)
                || prompts.iter().all(|value| {
                    value
                        .as_array()
                        .is_some_and(|ids| !ids.is_empty() && ids.iter().all(Value::is_u64))
                })
            {
                prompts.len() as u64
            } else {
                return Err(Failure::invalid("invalid completion prompt list"));
            };
            outputs = outputs
                .checked_mul(batch)
                .ok_or(Failure::invalid("too many completion outputs"))?;
        }
    }
    let total = tokens
        .checked_mul(outputs)
        .ok_or(Failure::invalid("too many completion tokens"))?;
    Ok((tokens, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_output_limits_are_forwarded_in_one_canonical_field() {
        let mut request = json!({"generation_config":{"candidate_count":3,"temperature":0.5}});
        assert_eq!(gemini(&mut request, 10).ok(), Some(30));
        assert_eq!(
            request,
            json!({"generationConfig":{"candidateCount":3,"maxOutputTokens":10,"temperature":0.5}})
        );
        let mut request = json!({"generationConfig":{"maxOutputTokens":1,"max_output_tokens":10}});
        assert!(gemini(&mut request, 10).is_err());
    }

    #[test]
    fn explicit_json_null_output_limits_are_treated_as_omitted() {
        let mut request = json!({"generationConfig": null});
        assert_eq!(gemini(&mut request, 10).ok(), Some(10));
        let mut request =
            json!({"generationConfig": {"maxOutputTokens": null, "candidateCount": null}});
        assert_eq!(gemini(&mut request, 10).ok(), Some(10));
        let chat = json!({"max_tokens": null, "max_completion_tokens": 5, "n": null});
        assert_eq!(
            text_generation(&chat, "/v1/chat/completions", 10, "max_completion_tokens").ok(),
            Some((5, 5))
        );
        let completion = json!({"max_tokens": null, "n": null, "best_of": null});
        assert_eq!(
            text_generation(&completion, "/v1/completions", 10, "max_tokens").ok(),
            Some((10, 10))
        );
    }
}
