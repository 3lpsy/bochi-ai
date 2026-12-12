# rum

[App](../app) installs the Rust panic hook. The signed-in [console](../page-app) calls `start` with its pseudonymous user ID and enabled settings from `/api/admin/rum-config`. `clear` withdraws tracking consent on sign-out. The [HTTP transport](../client) uses `report` for request failures.

The browser loader redacts credentials and coordinates before sending diagnostics. Session replay is disabled. The web build verifies the pinned SDK bundle and license and serves them from `/vendor/`. The Node tests exercise redaction, consent and the shipped configuration.
