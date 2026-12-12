# bochi-ai-handlers-inference

HTTP handlers for model discovery, model requests, the operator playground and OpenAI organization operations. The route table binds these functions directly.

`models` filters aliases by the virtual key grant and the resource team. `requests` handles stored Responses first, then passes a model call to the gateway's budget reservation and upstream dispatch. The playground goes through the same dispatch using the selected virtual key. `organization` forwards only catalogued operations through the separate organization credential.

The Responses and Realtime WebSocket handshake stays with the socket session machinery in the gateway crate.
