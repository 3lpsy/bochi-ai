use serde::Deserialize;

/// Ten minutes: past it a threshold is a typo, not a setting.
const SLOW_LIMIT_MS: u64 = 600_000;

/// The `[log]` table: when a request, a statement or an outbound call is warned about as slow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogSettings {
    /// A request slower than this to its response headers is warned about; 0 never warns.
    pub slow_request_ms: u64,
    /// A database statement slower than this is warned about; 0 never warns.
    pub slow_query_ms: u64,
    /// A call to a provider, a model or the OpenID provider slower than this is warned about;
    /// 0 never warns. A local model routinely takes seconds; half a minute is not routine.
    pub slow_outbound_ms: u64,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            slow_request_ms: 1_000,
            slow_query_ms: 200,
            slow_outbound_ms: 30_000,
        }
    }
}

impl LogSettings {
    /// Applies the `BOCHI_LOG_SLOW_*_MS` variables over the file; an empty variable is unset.
    pub(crate) fn apply_env(&mut self, var: impl Fn(&str) -> Option<String>) -> Result<(), String> {
        for (target, key) in [
            (&mut self.slow_request_ms, "BOCHI_LOG_SLOW_REQUEST_MS"),
            (&mut self.slow_query_ms, "BOCHI_LOG_SLOW_QUERY_MS"),
            (&mut self.slow_outbound_ms, "BOCHI_LOG_SLOW_OUTBOUND_MS"),
        ] {
            if let Some(value) = var(key).filter(|value| !value.is_empty()) {
                *target = value
                    .parse()
                    .map_err(|_| format!("{key} must be a whole number of milliseconds"))?;
            }
        }
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (field, value) in [
            ("slow_request_ms", self.slow_request_ms),
            ("slow_query_ms", self.slow_query_ms),
            ("slow_outbound_ms", self.slow_outbound_ms),
        ] {
            if value > SLOW_LIMIT_MS {
                return Err(format!("log.{field} must be from 0 to {SLOW_LIMIT_MS}"));
            }
        }
        Ok(())
    }
}
