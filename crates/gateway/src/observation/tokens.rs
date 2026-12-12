use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::Value;

#[derive(Default, Clone, Copy)]
pub(crate) struct Tokens {
    pub input: i64,
    pub output: i64,
    pub cached: i64,
    input_reported: bool,
    output_reported: bool,
}
impl Tokens {
    pub fn is_complete(&self, path: &str) -> bool {
        if !bochi_ai_route_catalog::is_inference(path)
            || matches!(
                path,
                "/v1/audio/speech"
                    | "/v1/audio/transcriptions"
                    | "/v1/audio/translations"
                    | "/v1/images/generations"
                    | "/v1/images/edits"
                    | "/v1/images/variations"
                    | "/v1/moderations"
            )
            || path.ends_with(":embedContent")
            || path.ends_with(":batchEmbedContents")
            || path.ends_with(":predict")
        {
            return true;
        }
        self.input_reported
            && (self.output_reported
                || matches!(
                    path,
                    "/v1/embeddings" | "/v1/messages/count_tokens" | "/v1/responses/input_tokens"
                )
                || path.ends_with(":countTokens"))
    }
    pub fn inspect(&mut self, val: &Value) {
        let native = val["type"] == "message_start"
            || val["type"] == "message_delta"
            || val["type"] == "message";
        let Some(u) = val
            .get("usage")
            .filter(|v| v.is_object())
            .or_else(|| val.pointer("/response/usage").filter(|v| v.is_object()))
            .or_else(|| val.pointer("/message/usage").filter(|v| v.is_object()))
            .or_else(|| val.get("usageMetadata").filter(|v| v.is_object()))
            .or_else(|| val.get("usage_metadata").filter(|v| v.is_object()))
            .or_else(|| {
                val.pointer("/response/usageMetadata")
                    .filter(|v| v.is_object())
            })
            .or_else(|| {
                val.pointer("/response/usage_metadata")
                    .filter(|v| v.is_object())
            })
            .or_else(|| val.get("input_tokens").map(|_| val))
        else {
            // Gemini `:countTokens` returns top-level `totalTokens` without a usage wrapper.
            if let Some(total) = val
                .get("totalTokens")
                .or_else(|| val.get("total_tokens"))
                .and_then(Value::as_i64)
                .filter(|n| *n >= 0)
            {
                self.input = total;
                self.input_reported = true;
                if let Some(cached) = val
                    .get("cachedContentTokenCount")
                    .or_else(|| val.get("cached_content_token_count"))
                    .and_then(Value::as_i64)
                    .filter(|n| *n >= 0)
                {
                    self.cached = cached.min(self.input);
                }
            }
            return;
        };
        let count = |ks: &[&str]| {
            ks.iter()
                .find_map(|k| u.get(k)?.as_i64().filter(|n| *n >= 0))
        };
        if let Some(mut input) = count(&[
            "input_tokens",
            "prompt_tokens",
            "promptTokenCount",
            "prompt_token_count",
        ]) {
            if native {
                input = input
                    .saturating_add(count(&["cache_read_input_tokens"]).unwrap_or(0))
                    .saturating_add(count(&["cache_creation_input_tokens"]).unwrap_or(0));
            }
            self.input = input;
            self.input_reported = true;
        }
        let base_output = count(&[
            "output_tokens",
            "completion_tokens",
            "candidatesTokenCount",
            "candidates_token_count",
        ]);
        let thoughts = count(&["thoughtsTokenCount", "thoughts_token_count"]);
        if base_output.is_some() || thoughts.is_some() {
            self.output = base_output
                .unwrap_or(0)
                .saturating_add(thoughts.unwrap_or(0));
            self.output_reported = true;
        }
        if let Some(cached) = u
            .pointer("/input_tokens_details/cached_tokens")
            .or_else(|| u.pointer("/input_token_details/cached_tokens"))
            .or_else(|| u.pointer("/prompt_tokens_details/cached_tokens"))
            .and_then(Value::as_i64)
            .filter(|n| *n >= 0)
            .or_else(|| {
                count(&[
                    "cache_read_input_tokens",
                    "cachedContentTokenCount",
                    "cached_content_token_count",
                ])
            })
        {
            self.cached = cached.min(self.input);
        }
    }
}
/// Bounds and reservations price every prompt token at the input rate.
pub(crate) fn price(model: &ModelDeploymentConfigData, input: u64, output: u64) -> i64 {
    price_observed(model, input, 0, output)
}
/// Cached prompt tokens use the cached rate when the model sets one. A prompt over the long-context
/// threshold bills every token at that band's rates.
pub(crate) fn price_observed(
    model: &ModelDeploymentConfigData,
    input: u64,
    cached: u64,
    output: u64,
) -> i64 {
    let (input_rate, cached_rate, output_rate) = match model
        .long_context
        .filter(|band| input > u64::from(band.threshold_tokens))
    {
        Some(band) => (
            band.input_micros_per_million,
            band.cached_input_micros_per_million,
            band.output_micros_per_million,
        ),
        None => (
            model.input_micros_per_million,
            model.cached_input_micros_per_million,
            model.output_micros_per_million,
        ),
    };
    let input_rate = input_rate.max(0);
    let cached = cached.min(input);
    let cached_rate = cached_rate.map_or(input_rate, |rate| rate.max(0));
    let input_cost = i128::from(input - cached) * i128::from(input_rate)
        + i128::from(cached) * i128::from(cached_rate);
    let output_cost = i128::from(output) * i128::from(output_rate.max(0));
    let micros = input_cost
        .saturating_add(output_cost)
        .saturating_add(999999)
        / 1000000
        + i128::from(model.request_micros.max(0));
    i64::try_from(micros).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{price, price_observed};
    use serde_json::json;

    // Haiku-style band: $0.10/$0.50/$0.01 up to 100K, $0.50/$2.50/$0.05 above it.
    fn banded() -> bochi_ai_wire_models::ModelDeploymentConfigData {
        serde_json::from_value(json!({
            "target":"provider:test", "upstream_model":"m", "enabled":true, "max_output_tokens":10,
            "input_micros_per_million":100_000, "output_micros_per_million":500_000,
            "cached_input_micros_per_million":10_000,
            "long_context":{"threshold_tokens":100_000, "input_micros_per_million":500_000,
                "output_micros_per_million":2_500_000, "cached_input_micros_per_million":50_000},
        }))
        .unwrap()
    }

    #[test]
    fn a_prompt_over_the_threshold_bills_every_token_at_the_band() {
        let model = banded();
        // At the threshold: 80K fresh x 0.10 + 20K cached x 0.01 + 1M out x 0.50.
        assert_eq!(
            price_observed(&model, 100_000, 20_000, 1_000_000),
            8_000 + 200 + 500_000
        );
        // One token over: the whole request moves to the band.
        assert_eq!(
            price_observed(&model, 100_001, 20_000, 1_000_000),
            40_001 + 1_000 + 2_500_000
        );
        // Reservations take the band too, so they stay an upper bound.
        assert_eq!(price(&model, 200_000, 0), 100_000);
    }

    #[test]
    fn inspects_wrapped_antigravity_snake_case_thoughts_only_and_singular_cache() {
        let mut antigravity = super::Tokens::default();
        antigravity.inspect(&json!({
            "response": {
                "usageMetadata": {
                    "promptTokenCount": 120,
                    "candidatesTokenCount": 30,
                    "thoughtsTokenCount": 15,
                    "cachedContentTokenCount": 40
                }
            }
        }));
        assert_eq!(
            (antigravity.input, antigravity.output, antigravity.cached),
            (120, 45, 40)
        );
        assert!(antigravity.is_complete("/v1/chat/completions"));

        let mut snake_thoughts_only = super::Tokens::default();
        snake_thoughts_only.inspect(&json!({
            "usage_metadata": {
                "prompt_token_count": 50,
                "thoughts_token_count": 25,
                "cached_content_token_count": 10
            }
        }));
        assert_eq!(
            (
                snake_thoughts_only.input,
                snake_thoughts_only.output,
                snake_thoughts_only.cached
            ),
            (50, 25, 10)
        );
        assert!(snake_thoughts_only.is_complete("/v1/chat/completions"));

        let mut singular = super::Tokens::default();
        singular.inspect(&json!({
            "usage": {
                "input_tokens": 80,
                "input_token_details": {"cached_tokens": 20}
            }
        }));
        assert_eq!((singular.input, singular.cached), (80, 20));
        assert!(singular.is_complete("/v1/responses/input_tokens"));

        let mut gemini_count = super::Tokens::default();
        assert!(!gemini_count.is_complete("/v1beta/models/g:countTokens"));
        gemini_count.inspect(&json!({"totalTokens": 77, "cachedContentTokenCount": 12}));
        assert_eq!((gemini_count.input, gemini_count.cached), (77, 12));
        assert!(gemini_count.is_complete("/v1beta/models/g:countTokens"));

        let empty = super::Tokens::default();
        for path in [
            "/v1/files",
            "/v1/audio/speech",
            "/v1/audio/transcriptions",
            "/v1/images/generations",
            "/v1/moderations",
            "/v1beta/models/emb:embedContent",
            "/v1beta/models/emb:batchEmbedContents",
            "/v1beta/models/img:predict",
        ] {
            assert!(empty.is_complete(path), "expected complete for {path}");
        }
        assert!(!empty.is_complete("/v1/chat/completions"));
        assert!(!empty.is_complete("/v1beta/models/g:generateContent"));
    }
}
