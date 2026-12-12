# Browser monitoring contracts

The [RUM configuration handler](../rum-config/src/response.rs) returns `BrowserRumConfigData` to the [console shell](../../webui/page-app/src/shell.rs). When monitoring is enabled, the response includes the browser SDK settings and the operator’s pseudonymous ID. When disabled, `rum` is null and the response omits `user`.
