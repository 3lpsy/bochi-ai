# Gateway process

The `bochi-ai-server` binary accepts `--config <file>`. [main](src/main.rs) loads the configuration and initializes logging. [serve](src/service.rs) takes the exclusive database lock, opens SQLite, loads the TLS identity and reconciles interrupted spend reservations before binding the HTTPS listener.

The process starts subscription monitoring and [retention](src/retention.rs), restores saved telemetry settings, and serves the [HTTP API](../../routes/) and Dioxus bundle on one origin. The [browser journey](../e2e/) calls the same entry point with a temporary database.
