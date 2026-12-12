pub fn init() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("bochi_ai=info"))
        .with_target(false)
        .init();
}
