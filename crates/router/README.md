# HTTP server and console fallback

The [server](../server/src/service.rs) gives `router` the access service, gateway and built web directory. It mounts the [HTTP API](../../routes/src/api.rs) before the Dioxus fallback. All endpoint registrations are in [routes/](../../routes/).

[Asset serving](src/compose.rs) sends the console shell for browser navigation, serves individual files by path and sets the browser security headers. Unknown API paths return HTTP 404. The server wraps the router in [`log_requests`](src/request_log.rs), one span and one line per request named by its route template plus a warning past `log.slow_request_ms`, and the telemetry crate's `trace_request`. The [integration suite](tests/it/) calls the assembled router with a temporary SQLite database and TLS provider fixtures.
