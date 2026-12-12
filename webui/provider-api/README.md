# bochi-ai-webui-provider-api

Dioxus context provider for the browser API client (`ApiClient<WebTransport>`).

- `ApiProvider`: mounted above `Router::<Route> {}` in `webui/app` to provide the shared
  `ApiContext`.
- `use_api()` / `current_client()`: read the shared `WebApiClient` inside components and async
  client helpers.
- `WebTransport`: wraps `bochi_ai_apiclient::HttpTransport::same_origin()`, clears RUM and
  redirects to `/signin` when a data route answers 401, and reports transport and server errors
  through `bochi-ai-webui-rum`.

## Callers

- `webui/app`: mounts `ApiProvider` above `Router::<Route> {}`.
- `webui/client`: routes typed console client calls through `current_client()`.
