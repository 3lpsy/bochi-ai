# bochi-ai-antigravity

Translates between the Responses format and Google Antigravity's Cloud Code API. [adapters](../adapters) calls it for the `antigravity` subscription kind; nothing here does network I/O.

`to_generate` wraps a Responses request as a Gemini `generateContent` body inside the envelope `v1internal:streamGenerateContent` expects: `project`, `model`, `requestType`, `requestId` and `request`. `Events` reads the reply's SSE chunks, each a `{"response": …}` Gemini chunk, and emits Responses events.

Google publishes no documentation for this API. The shapes follow [CLIProxyAPI](https://github.com/router-for-me/CLIProxyAPI/tree/925a45feffcf925e6dc92bbea1c25421d8a07074/internal/translator/antigravity) at the commit linked, and the comments name the file each one comes from.

Text, images as base64, function tools and tool results translate. Thought parts are dropped. A JSON schema response format, hosted tools and image URLs are refused as unsupported. The stream has no terminal event of its own: a chunk with a `finishReason` ends it once usage has arrived, and `Events::finish` settles a stream that ended without usage.
