# bochi-ai-gateway

The [server](../server/src/service.rs) constructs `Gateway` with the record store, access service and optional upstream CA. Before accepting requests it calls `Gateway::recover_interrupted` under the database lock. Recovery settles outstanding budget holds at the reserved estimate and records the interrupted request in the same transaction.

## HTTP inference

The [inference handlers](../handlers-inference/src/requests.rs) check local Responses operations with `stored_response`, then call `dispatch` with the authenticated key and request. For a Chat Completions call, dispatch checks the model grant and team, loads the alias and policy, selects the upstream account and reserves the permitted spend. The HTTP body limit is 64 MiB. Access to upstream resources requires a team-dedicated model.

Compatible providers receive their native payloads. Subscription requests use [protocol adapters](../adapters). The response relay counts upstream usage or settles an estimate if the call ends without enough information. The request log, usage and settlement share a database transaction.

When full request logging is enabled for a deployment, the [capture code](src/capture/exchange.rs) takes the submitted HTTP body before model substitution and the client-facing reply after translation. It captures JSON, multipart, binary and SSE bodies. Small bodies stay in memory. Larger bodies spill to anonymous encrypted files beside the database. A bounded writer queue applies backpressure when storage falls behind. The stored detail marks interrupted delivery and storage failures. Credential-management operations and input rejected by the credential guard carry an omission reason. Bochi masks known caller and provider credentials and withholds bodies containing encoded or fragmented credential echoes. A graceful shutdown drains pending captures.

## WebSockets

`websocket::upgrade` accepts Responses and Realtime sockets. A Responses client may select the model in its first response.create event, the query parameter or the model header. The socket stays on one upstream account. Each turn rechecks grants, pool eligibility, price, traffic limits and budget. A compatible Responses provider can interleave up to 16 active named streams. Earlier replies on the socket and gateway-stored Responses can supply history.

Realtime requires a model at handshake and a team-dedicated compatible provider. Metered sessions accept explicit out-of-conversation text turns. The gateway reserves the configured input ceiling and requested output cap before sending. Unmetered sessions can also send audio and conversation updates with manual turn detection. Codex subscriptions cannot enforce an explicit output cap. A write failure or turn timeout ends the affected turn without replay.

Full logging groups WebSocket events by turn and stream ID as newline-delimited JSON. Realtime stages input events for the next turn and associates cancellation with the active turn. Closing a socket saves the frames delivered so far. An explicit session ID groups turns for one team and key. Without one, WebSockets use a connection ID and stored HTTP Responses carry a session ID through their verified local parent.
