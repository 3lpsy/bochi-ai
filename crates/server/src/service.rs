use anyhow::{Context, Result};
use axum_server::{Handle, tls_rustls::RustlsConfig};
use base64::{Engine, engine::general_purpose::STANDARD};
use bochi_ai_access::Access;
use bochi_ai_config::Config;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, operation_result};
use std::{net::SocketAddr, time::Duration};
use tokio::sync::oneshot;

pub async fn serve(cfg: Config, handle: Handle<SocketAddr>) -> Result<()> {
    serve_with_shutdown(cfg, handle, None).await
}

pub async fn serve_with_shutdown(
    cfg: Config,
    handle: Handle<SocketAddr>,
    shutdown: Option<oneshot::Receiver<()>>,
) -> Result<()> {
    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();
    // Before anything worth a span: the provider is installed here, or never.
    let mut telemetry = bochi_ai_telemetry::TracingRuntime::new(
        &cfg.telemetry.tracing,
        env!("CARGO_PKG_VERSION"),
        option_env!("BOCHI_SOURCE_REVISION"),
    )
    .map_err(anyhow::Error::msg)?;
    tracing::info!(tracing = %cfg.telemetry.tracing.describe(), "trace export");
    bochi_ai_trace_context::set_slow_query_threshold(Duration::from_millis(cfg.log.slow_query_ms));
    let slow_outbound = Duration::from_millis(cfg.log.slow_outbound_ms);
    bochi_ai_trace_context::set_slow_outbound_threshold(slow_outbound);
    bochi_ai_record_store::set_db_error_logger(|error| {
        tracing::error!(error = %error, "record store database error");
    });
    let key = tokio::fs::read_to_string(&cfg.master_key_file)
        .await
        .context("cannot read master key file")?;
    let key: [u8; 32] = STANDARD
        .decode(key.trim())
        .ok()
        .and_then(|v| v.try_into().ok())
        .context("storage key must be 32 bytes encoded in base64")?;
    let bootstrap = tokio::fs::read_to_string(&cfg.bootstrap_token_file)
        .await
        .context("cannot read bootstrap token file")?;
    if let Some(dir) = cfg.database.parent() {
        tokio::fs::create_dir_all(dir).await?
    }
    // One listener owns rate counters and reconciles abandoned holds for this database.
    let mut lock_name = cfg.database.as_os_str().to_owned();
    lock_name.push(".lock");
    let instance_lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_name)
        .context("cannot open the database instance lock")?;
    instance_lock
        .try_lock()
        .context("another gateway holds this database")?;
    let store = RecordStore::connect(&cfg.database, &key).await?;
    let access = Access::new(store.clone(), bootstrap.trim(), &cfg.public_origin)?;
    let upstream_ca = match &cfg.upstream_ca_file {
        Some(p) => Some(
            tokio::fs::read(p)
                .await
                .context("cannot read upstream CA bundle")?,
        ),
        None => None,
    };
    let gateway = Gateway::new(
        store.clone(),
        access.clone(),
        upstream_ca.as_deref(),
        cfg.organization_provider.clone(),
    )?;
    let tls = RustlsConfig::from_pem_file(cfg.tls_certificate, cfg.tls_private_key)
        .await
        .context("cannot load server TLS identity")?;
    let recovered = operation_result(Operation::StartupRecover, gateway.recover_interrupted())
        .await
        .context("cannot reconcile interrupted requests")?;
    if recovered > 0 {
        tracing::warn!(count = recovered, "reconciled interrupted requests");
    }
    let monitor = bochi_ai_subscriptions::start_monitor(store.clone());
    let retention = crate::retention::start_retention(store.clone(), access.clone());
    let router = bochi_ai_router::router(
        store,
        access,
        gateway.clone(),
        cfg.web_root,
        cfg.organization_provider,
        cfg.rum,
    )
    .layer(axum::middleware::from_fn_with_state(
        bochi_ai_router::RequestLog {
            slow_request_ms: cfg.log.slow_request_ms,
        },
        bochi_ai_router::log_requests,
    ))
    .layer(axum::middleware::from_fn_with_state(
        telemetry.is_enabled(),
        bochi_ai_telemetry::trace_request,
    ));
    let drain_signal = shutdown.map(|rx| {
        let gateway = gateway.clone();
        tokio::spawn(async move {
            if rx.await.is_ok() {
                // Cancel active relays immediately so connections close within the listener grace window.
                gateway.drain_requests().await;
            }
        })
    });
    tracing::info!("gateway listening");
    let result = axum_server::bind_rustls(cfg.listen, tls)
        .handle(handle)
        .serve(router.into_make_service_with_connect_info::<SocketAddr>())
        .await;
    let _ = tokio::time::timeout(Duration::from_secs(8), gateway.drain_requests()).await;
    if let Some(task) = drain_signal {
        task.abort();
    }
    monitor.abort();
    retention.abort();
    telemetry.shutdown();
    result.context("gateway listener failed")
}
