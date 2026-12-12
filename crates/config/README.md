# Server configuration

[Config::load](src/settings.rs) reads the TOML file passed to the server, validates its HTTPS public origin and resolves relative file paths against the configuration directory. It validates the optional organization provider ID and browser monitoring settings before startup. [Trace export](src/tracing.rs) is the `[telemetry.tracing]` table; the `BOCHI_TRACING_*` variables override it, and an enabled exporter must name a credential-free HTTPS endpoint. [Slow thresholds](src/log.rs) are the `[log]` table (`slow_request_ms`, `slow_query_ms`, `slow_outbound_ms`, each 0 to 600000, 0 never warns); the `BOCHI_LOG_SLOW_*_MS` variables override it.

The [example configuration](../../config.example.toml) covers the listener, SQLite database, storage key, bootstrap token, TLS identity, web bundle and optional upstream CA. The [server](../server/src/service.rs) reads the referenced files when it starts.
