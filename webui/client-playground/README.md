# client-playground

[The playground provider](../provider-playground) calls `chat` with the model, key ID, conversation ID, and chat body. Model tests call `complete` with the chosen endpoint. The client posts to `/api/admin/playground/{model}` and sends the key ID and endpoint in the gateway's request headers.

For an ordinary response the callback receives formatted JSON. For a stream it receives text and tool-call deltas as they arrive. The reader bounds each SSE line and distinguishes a completion event from upstream failure or a connection that ended midstream.
