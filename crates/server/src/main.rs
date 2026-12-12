use anyhow::Result;
use axum_server::Handle;
use bochi_ai_config::Config;
use clap::Parser;
use std::{path::PathBuf, time::Duration};

#[derive(Parser)]
#[command(version, about = "Bochi AI gateway")]
struct Cli {
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,
}
#[tokio::main]
async fn main() -> Result<()> {
    bochi_ai_logging::init();
    let cfg = Config::load(&Cli::parse().config)?;
    let handle = Handle::new();
    let shutdown = handle.clone();
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = stop_tx.send(());
        shutdown.graceful_shutdown(Some(Duration::from_secs(20)));
    });
    bochi_ai_server::serve_with_shutdown(cfg, handle, Some(stop_rx)).await
}
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}};
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
