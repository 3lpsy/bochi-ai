use crate::{Config, ConfigError};
use std::{collections::HashMap, path::PathBuf};

const BASE: &str = r#"
listen = "127.0.0.1:8443"
public_origin = "https://gateway.example"
database = "data/gateway.sqlite"
master_key_file = "data/storage.key"
bootstrap_token_file = "data/bootstrap.token"
tls_certificate = "data/server.crt"
tls_private_key = "data/server.key"
web_root = "dist"
"#;

fn load(extra: &str, env: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, format!("{BASE}{extra}")).unwrap();
    let env: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    Config::load_with(&path, |name| env.get(name).cloned())
}

#[test]
fn tracing_is_off_unless_configured_and_then_nothing_is_judged() {
    let config = load("", &[]).unwrap();
    assert!(!config.telemetry.tracing.enabled);
    assert_eq!(config.telemetry.tracing.describe(), "off");
    let config = load("[telemetry.tracing]\nendpoint = \"not a url\"\n", &[]).unwrap();
    assert!(!config.telemetry.tracing.enabled);
}

#[test]
fn variables_override_the_file_and_relative_header_files_resolve() {
    let file = "[telemetry.tracing]\nenabled = false\nheaders_file = \"otlp.json\"\n";
    let config = load(
        file,
        &[
            ("BOCHI_TRACING_ENABLED", "true"),
            (
                "BOCHI_TRACING_ENDPOINT",
                "https://collector.example/v1/traces",
            ),
            ("BOCHI_TRACING_SAMPLE_RATE", "0.5"),
            ("BOCHI_TRACING_ENVIRONMENT", "homelab"),
            ("BOCHI_TRACING_SERVICE_NAME", ""),
        ],
    )
    .unwrap();
    let tracing = &config.telemetry.tracing;
    assert!(tracing.enabled);
    assert_eq!(tracing.sample_rate, 0.5);
    assert_eq!(tracing.service_name, "bochi-ai");
    assert_eq!(
        tracing.describe(),
        "on, service bochi-ai, environment homelab"
    );
    let headers = tracing.headers_file.as_ref().unwrap();
    assert!(headers.is_absolute() && headers.ends_with(PathBuf::from("otlp.json")));
}

#[test]
fn an_enabled_exporter_needs_a_private_https_endpoint_and_a_ratio() {
    for (endpoint, rate) in [
        ("http://collector.example/v1/traces", "0.1"),
        ("https://user:pass@collector.example/v1/traces", "0.1"),
        ("https://collector.example/v1/traces?token=secret", "0.1"),
        ("https://collector.example/v1/traces", "1.5"),
    ] {
        let refused = load(
            "",
            &[
                ("BOCHI_TRACING_ENABLED", "true"),
                ("BOCHI_TRACING_ENDPOINT", endpoint),
                ("BOCHI_TRACING_SAMPLE_RATE", rate),
            ],
        );
        let Err(ConfigError::Tracing(reason)) = refused else {
            panic!("{endpoint} {rate} was accepted");
        };
        assert!(
            !reason.contains("secret") && !reason.contains("pass"),
            "{reason}"
        );
    }
    assert!(matches!(
        load("", &[("BOCHI_TRACING_ENABLED", "yes")]),
        Err(ConfigError::Tracing(_))
    ));
}

#[test]
fn slow_thresholds_default_like_the_siblings_and_variables_override_them() {
    let config = load("", &[]).unwrap();
    let log = config.log;
    assert_eq!(
        (log.slow_request_ms, log.slow_query_ms, log.slow_outbound_ms),
        (1_000, 200, 30_000)
    );
    let config = load(
        "[log]\nslow_query_ms = 50\n",
        &[("BOCHI_LOG_SLOW_OUTBOUND_MS", "0")],
    )
    .unwrap();
    assert_eq!(
        (config.log.slow_query_ms, config.log.slow_outbound_ms),
        (50, 0)
    );
    for refused in ["600001", "fast"] {
        assert!(matches!(
            load("", &[("BOCHI_LOG_SLOW_REQUEST_MS", refused)]),
            Err(ConfigError::Log(_))
        ));
    }
}
