use serde::Deserialize;
use std::path::PathBuf;

const ENDPOINT_RULE: &str = "telemetry.tracing.endpoint must be a credential-free HTTPS URL";

/// The `[telemetry]` table.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TelemetrySettings {
    pub tracing: TracingSettings,
}

/// Export of traces to an OTLP/HTTP collector. Off by default; the endpoint's credentials
/// live in `headers_file`, never here.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TracingSettings {
    pub enabled: bool,
    /// The collector's complete traces URL, such as `https://collector.example.com/v1/traces`.
    pub endpoint: String,
    /// A private JSON object of the headers each export carries.
    pub headers_file: Option<PathBuf>,
    /// The share of traces kept, from 0 to 1.
    pub sample_rate: f64,
    pub service_name: String,
    pub environment: String,
}

impl Default for TracingSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: String::new(),
            headers_file: None,
            sample_rate: 0.1,
            service_name: "bochi-ai".into(),
            environment: "production".into(),
        }
    }
}

fn is_identifier(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

impl TracingSettings {
    /// Checks the settings an enabled exporter needs. Disabled, nothing is read or judged.
    pub fn validate(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        let endpoint = url::Url::parse(&self.endpoint).map_err(|_| ENDPOINT_RULE)?;
        if endpoint.scheme() != "https"
            || endpoint.host_str().is_none()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || self.endpoint.chars().any(char::is_whitespace)
        {
            return Err(ENDPOINT_RULE.into());
        }
        if !self.sample_rate.is_finite() || !(0.0..=1.0).contains(&self.sample_rate) {
            return Err("telemetry.tracing.sample_rate must be a finite ratio from 0 to 1".into());
        }
        for (field, value) in [
            ("service_name", &self.service_name),
            ("environment", &self.environment),
        ] {
            if !is_identifier(value) {
                return Err(format!(
                    "telemetry.tracing.{field} must be a bounded identifier"
                ));
            }
        }
        Ok(())
    }

    /// The startup line. It names neither the endpoint nor a header.
    pub fn describe(&self) -> String {
        if self.enabled {
            format!(
                "on, service {}, environment {}",
                self.service_name, self.environment
            )
        } else {
            "off".to_owned()
        }
    }

    /// Applies the `BOCHI_TRACING_*` variables over the file; an empty variable is unset.
    pub(crate) fn apply_env(&mut self, var: impl Fn(&str) -> Option<String>) -> Result<(), String> {
        let read = |name| var(name).filter(|value: &String| !value.is_empty());
        if let Some(value) = read("BOCHI_TRACING_ENABLED") {
            self.enabled = match value.as_str() {
                "true" => true,
                "false" => false,
                _ => return Err("BOCHI_TRACING_ENABLED must be true or false".into()),
            };
        }
        if let Some(value) = read("BOCHI_TRACING_SAMPLE_RATE") {
            self.sample_rate = value
                .parse()
                .map_err(|_| "BOCHI_TRACING_SAMPLE_RATE must be a finite ratio from 0 to 1")?;
        }
        if let Some(value) = read("BOCHI_TRACING_HEADERS_FILE") {
            self.headers_file = Some(value.into());
        }
        for (target, key) in [
            (&mut self.endpoint, "BOCHI_TRACING_ENDPOINT"),
            (&mut self.service_name, "BOCHI_TRACING_SERVICE_NAME"),
            (&mut self.environment, "BOCHI_TRACING_ENVIRONMENT"),
        ] {
            if let Some(value) = read(key) {
                *target = value;
            }
        }
        Ok(())
    }
}
