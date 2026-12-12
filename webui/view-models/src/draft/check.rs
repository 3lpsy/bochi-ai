use super::ModelDraft;
use crate::target::TargetKind;
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::{parse_count, parse_money};
use bochi_ai_wire_meta::is_valid_id;
use bochi_ai_wire_models::ModelDeploymentConfigData;

const PRICE_CAP: i64 = 1_000_000_000;

impl ModelDraft {
    /// Checks every field and reports each problem on its wire field name. A pool keeps its
    /// prices: the plan covers its traffic, but a metered fallback bills at them.
    pub(crate) fn check(&self) -> Result<(String, ModelDeploymentConfigData), FieldErrors> {
        let mut errors = FieldErrors::default();
        let alias = self.alias.trim();
        if alias.is_empty() {
            errors.insert("id", "Name the model as clients will request it.");
        } else if !is_valid_id(alias) {
            errors.insert(
                "id",
                "Use up to 128 letters, digits, dots, dashes, underscores or colons.",
            );
        }
        let target = self.target();
        if target.is_none() {
            errors.insert("target", "Choose where requests go.");
        }
        let upstream = self.upstream.trim();
        if upstream.is_empty() || upstream.len() > 256 || upstream.chars().any(char::is_control) {
            errors.insert(
                "upstream_model",
                "Enter the model name the provider expects.",
            );
        }
        let mut count =
            |field: &'static str, text: &str, max: u32, message: &'static str| match parse_count(
                text,
            )
            .and_then(|n| u32::try_from(n).ok())
            {
                Some(n) if (1..=max).contains(&n) => n,
                _ => {
                    errors.insert(field, message);
                    0
                }
            };
        let max_input = count(
            "max_input_tokens",
            &self.max_input,
            10_000_000,
            "Enter a context window from 1 to 10,000,000 tokens.",
        );
        let max_output = count(
            "max_output_tokens",
            &self.max_output,
            1_000_000,
            "Enter a cap from 1 to 1,000,000 tokens.",
        );
        let timeout = count(
            "timeout_seconds",
            &self.timeout,
            3_600,
            "Enter 1 to 3,600 seconds.",
        );
        let mut days = |field, text: &str| {
            if text.trim().is_empty() {
                return None;
            }
            Some(count(
                field,
                text,
                3650,
                "Enter 1 to 3,650 days or leave blank to inherit.",
            ) as u16)
        };
        let archive = days("full_request_archive_days", &self.full_request_archive_days);
        let prune = days("full_request_prune_days", &self.full_request_prune_days);
        if archive.zip(prune).is_some_and(|(a, p)| a > p && p > 0) {
            errors.insert(
                "full_request_archive_days",
                "Choose an archive age at or before the deletion age.",
            );
        }
        if max_input > 0 && max_output > max_input {
            errors.insert(
                "max_output_tokens",
                "The output cap cannot exceed the context window.",
            );
        }
        let mut price = |field: &'static str, text: &str| -> Option<i64> {
            match parse_money(text) {
                Ok(Some(micros)) if micros > PRICE_CAP => {
                    errors.insert(field, "Enter at most $1,000.");
                    None
                }
                Ok(value) => value,
                Err(message) => {
                    errors.insert(field, message);
                    None
                }
            }
        };
        let input = price("input_micros_per_million", &self.input).unwrap_or(0);
        let output = price("output_micros_per_million", &self.output).unwrap_or(0);
        let cached = price("cached_input_micros_per_million", &self.cached);
        let request = price("request_micros", &self.request).unwrap_or(0);
        if cached.is_some_and(|c| c > input) {
            errors.insert(
                "cached_input_micros_per_million",
                "Cached input cannot cost more than input.",
            );
        }
        let long_context = self
            .long_context
            .as_ref()
            .and_then(|band| band.check((input, output, max_input), &mut errors));
        if !errors.is_empty() {
            return Err(errors);
        }
        let team = self.resource_team.trim();
        Ok((
            alias.to_owned(),
            ModelDeploymentConfigData {
                target: target.map(|t| t.to_string()).unwrap_or_default(),
                upstream_model: upstream.to_owned(),
                input_micros_per_million: input,
                output_micros_per_million: output,
                cached_input_micros_per_million: cached,
                long_context,
                request_micros: request,
                max_input_tokens: max_input,
                max_output_tokens: max_output,
                timeout_seconds: timeout,
                enabled: self.enabled,
                full_request_logging: self.full_request_logging,
                full_request_archive_days: archive,
                full_request_prune_days: prune,
                resource_team: (self.target_kind == TargetKind::Provider && !team.is_empty())
                    .then(|| team.to_owned()),
                capabilities: self.capabilities.clone(),
            },
        ))
    }
}
