# bochi-ai-adapters

The [gateway](../gateway/src/forward.rs) calls `prepare(kind, path, body, upstream_model, account)` after selecting a subscription. A `Prepared` contains the native path, JSON body, provider headers and a `Reply` describing the response format. Authentication and network I/O stay with the gateway.

For example, a Chat Completions request on a Codex subscription becomes a streaming Responses request with the configured upstream model. The gateway passes provider bytes and the reply plan to `translate`. It emits Chat chunks for a streaming caller or assembles one Chat completion for a nonstreaming caller. Tool-call IDs, arguments and cached token counts survive the conversion.

| Subscription | Native operations | Additional client formats |
| --- | --- | --- |
| Codex | Responses, Responses compact | Chat Completions |
| Claude | Messages, token counting | Chat Completions and Responses translated to Messages |
| Antigravity | none | Chat Completions and Responses translated by [antigravity](../antigravity) to Cloud Code's wrapped `generateContent` |

`Reply::is_passthrough` identifies native replies. Unsupported inputs return `AdapterError::Unsupported` during preparation. Translated streams require a terminal provider event. Antigravity's stream has none, so its reply ends on a finish reason. An incomplete response caused by a token limit is a valid terminal event. A truncated stream fails. Translation caps a buffered SSE event and retained Codex output items at 16 MiB.
