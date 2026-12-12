use serde::Deserialize;
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
};
use url::Url;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub public_origin: String,
    #[serde(default)]
    pub rum: bochi_ai_rum_config::Settings,
    #[serde(default)]
    pub telemetry: crate::TelemetrySettings,
    #[serde(default)]
    pub log: crate::LogSettings,
    pub upstream_ca_file: Option<PathBuf>,
    pub organization_provider: Option<String>,
    pub database: PathBuf,
    pub master_key_file: PathBuf,
    pub bootstrap_token_file: PathBuf,
    pub tls_certificate: PathBuf,
    pub tls_private_key: PathBuf,
    pub web_root: PathBuf,
}
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read configuration file")]
    Read,
    #[error("invalid server configuration")]
    Invalid,
    #[error("{0}")]
    Tracing(String),
    #[error("{0}")]
    Log(String),
}
impl Config {
    /// Reads the file, then the `BOCHI_TRACING_*` variables over its `[telemetry.tracing]`.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        Self::load_with(path, |name| std::env::var(name).ok())
    }

    pub(crate) fn load_with(
        path: &Path,
        var: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let buf = std::fs::read_to_string(path).map_err(|_| ConfigError::Read)?;
        let mut cfg: Self = toml::from_str(&buf).map_err(|_| ConfigError::Invalid)?;
        cfg.log.apply_env(&var).map_err(ConfigError::Log)?;
        cfg.log.validate().map_err(ConfigError::Log)?;
        let tracing = &mut cfg.telemetry.tracing;
        tracing.apply_env(&var).map_err(ConfigError::Tracing)?;
        tracing.validate().map_err(ConfigError::Tracing)?;
        let url = Url::parse(&cfg.public_origin).map_err(|_| ConfigError::Invalid)?;
        if url.scheme() != "https"
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/"
        {
            return Err(ConfigError::Invalid);
        }
        cfg.public_origin = url.origin().ascii_serialization();
        let dir = path.parent().unwrap_or(Path::new("."));
        for value in [
            &mut cfg.database,
            &mut cfg.master_key_file,
            &mut cfg.bootstrap_token_file,
            &mut cfg.tls_certificate,
            &mut cfg.tls_private_key,
            &mut cfg.web_root,
        ] {
            if value.as_os_str().is_empty() {
                return Err(ConfigError::Invalid);
            }
            *value = dir.join(&*value);
        }
        if let Some(p) = cfg.upstream_ca_file.as_mut() {
            *p = dir.join(&*p)
        }
        if let Some(p) = cfg.telemetry.tracing.headers_file.as_mut() {
            *p = dir.join(&*p)
        }
        if cfg
            .organization_provider
            .as_ref()
            .is_some_and(|id| !bochi_ai_wire_meta::is_valid_id(id))
        {
            return Err(ConfigError::Invalid);
        }
        cfg.rum.validate().map_err(|_| ConfigError::Invalid)?;
        Ok(cfg)
    }
}
