# client

Thin browser API facade routing every console request through [provider-api](../provider-api) and
`bochi-ai-apiclient::ApiClient<WebTransport>`.

- `get<T>`, `get_with_params`, `post`, `write_json`, `delete_json_with_params`,
  `delete_with_params`, `post_empty`, `post_bearer`, `send_with`, and `send_stream` delegate to
  `current_client()` from [provider-api](../provider-api).
- Re-exports `ApiError` (`bochi_ai_apiclient::ApiClientError`), `FieldErrors`, `ApiResponse`,
  `ApiStream`, `Method`, and `segment`.

## Callers

- [Client-session](../client-session), [client-usage](../client-usage),
  [client-records](../client-records), [client-playground](../client-playground), and console views.
