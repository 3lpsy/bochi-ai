# bochi-ai-apiclient

Dual-target HTTP API client and pluggable `Transport` abstraction for the `bochi-ai` gateway API.

- `Transport`: carries `ApiRequest` to `ApiResponse` (and streaming `ApiStream` for playground SSE)
  and receives `ApiFailure` reports after failed calls.
- `HttpTransport`: browser `fetch` (`credentials: same-origin`, `x-bochi-request: 1`) on `wasm32`,
  `reqwest` with `rustls` on native targets.
- `ApiClient<T: Transport>`: typed JSON requests, query encoding, bearer auth, HTTP 204 writes,
  streaming responses, `FieldErrors`, and structured `ApiClientError` decoding.

## Callers

- `webui/provider-api`: wraps `HttpTransport::same_origin()` in `WebTransport` with RUM reporting
  and 401 session expiry handling.
- `webui/client` and `webui/client-*`: route console API calls through `ApiClient<WebTransport>`.
- Host unit tests exercising `ApiClient` over an in-memory mock `Transport`.
