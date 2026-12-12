use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::{count_text, parse_count, parse_money};
use bochi_ai_wire_models::LongContextPriceData;

/// The long-prompt band as typed: the threshold in tokens and its prices in dollars.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct BandDraft {
    pub threshold: String,
    pub input: String,
    pub output: String,
    pub cached: String,
}

impl BandDraft {
    pub(crate) fn from_band(band: &LongContextPriceData) -> Self {
        Self {
            threshold: count_text(band.threshold_tokens),
            input: super::usd_from_micros(band.input_micros_per_million),
            output: super::usd_from_micros(band.output_micros_per_million),
            cached: band
                .cached_input_micros_per_million
                .map(super::usd_from_micros)
                .unwrap_or_default(),
        }
    }

    /// Checks the band against the base prices and context; each problem lands on its field.
    pub(crate) fn check(
        &self,
        (input, output, max_input): (i64, i64, u32),
        errors: &mut FieldErrors,
    ) -> Option<LongContextPriceData> {
        let threshold = parse_count(&self.threshold)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n >= 1 && (max_input == 0 || *n < max_input));
        if threshold.is_none() {
            errors.insert(
                "long_context_threshold",
                "Enter a prompt size below the context window.",
            );
        }
        let mut price = |field: &'static str, text: &str, floor: i64| match parse_money(text) {
            Ok(Some(micros)) if micros < floor => {
                errors.insert(field, "Long prompts cannot cost less than short ones.");
                None
            }
            Ok(Some(micros)) if micros > 1_000_000_000 => {
                errors.insert(field, "Enter at most $1,000.");
                None
            }
            Ok(value) => Some(value),
            Err(message) => {
                errors.insert(field, message);
                None
            }
        };
        let band_input = price("long_context_input", &self.input, input).flatten();
        let band_output = price("long_context_output", &self.output, output).flatten();
        let cached = price("long_context_cached", &self.cached, 0);
        // `insert` keeps the first message, so a parse error above wins over these.
        if band_input.is_none() {
            errors.insert("long_context_input", "Enter the long-prompt input price.");
        }
        if band_output.is_none() {
            errors.insert("long_context_output", "Enter the long-prompt output price.");
        }
        let (band_input, cached) = (band_input?, cached?);
        if cached.is_some_and(|c| c > band_input) {
            errors.insert(
                "long_context_cached",
                "Cached input cannot cost more than input.",
            );
            return None;
        }
        Some(LongContextPriceData {
            threshold_tokens: threshold?,
            input_micros_per_million: band_input,
            output_micros_per_million: band_output?,
            cached_input_micros_per_million: cached,
        })
    }
}
