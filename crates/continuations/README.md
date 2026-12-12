# bochi-ai-continuations

Encrypted local history for the Responses API. [HTTP dispatch](../gateway/src/dispatch.rs) and [WebSocket turns](../gateway/src/websocket/turn.rs) call `prepare` with the authenticated team, virtual key, model alias and request body. The returned `Option<Capture>` controls whether the response is saved.

For example, `store: true` allocates a local response ID and disables upstream persistence for that request. For a JSON reply, the gateway calls `Capture::rewrite` and `Capture::save`. For server-sent events, `relay` rewrites response IDs and saves the completed or token-limited response before emitting its terminal event. Failed and interrupted replies leave no retrievable snapshot.

A later request with a local previous_response_id loads the prior inputs and output, checks the live team, key and model incarnations, and replays the supported items as inline input. The verified parent also supplies its session ID when the client omits one. A new chain uses the first local response ID. Text, function calls and tool outputs can be replayed. Background jobs and provider-managed conversations cannot be captured locally. A remote response ID can pass through only on a dedicated deployment.

The [stored-response handler](../gateway/src/stored.rs) uses `get`, `list_inputs` and `remove` for owner-scoped retrieval, pagination and deletion. Each stored snapshot fits within 1 MiB before encryption. Input and output lists are each limited to 512 items. Reads enforce the 30-day expiry immediately. The server's retention job calls `prune` to delete expired records.
