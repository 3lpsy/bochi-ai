# HTTP routes

[api.rs](src/api.rs) assembles the production API. Each group registers the HTTP method, path and handler. [The browser route table](../webui/routes/) maps console URLs to Dioxus pages.

| Group | Example | Handler |
| --- | --- | --- |
| [Inference](src/inference.rs) | `POST /v1/responses` forwards a model request. `GET /v1/responses` upgrades a WebSocket. | [HTTP requests](../crates/handlers-inference/src/requests.rs), [WebSocket upgrades](../crates/gateway/src/websocket/upgrade.rs) |
| [Directory](src/directory.rs) | `GET /api/admin/users` pages users. `PUT /api/admin/teams/{id}/members/{user_id}` changes a role. | [Native reads and writes](../crates/handlers-directory/src/native.rs), [common management routes](../crates/handlers-directory/src/lifecycle.rs) |
| [Keys, identity and spend](src/access.rs) | `POST /api/admin/keys/{key_id}/rotate`, `GET /api/auth/callback`, `GET /api/spend` | [Keys](../crates/handlers-keys/), [identity](../crates/handlers-identity/), [reports](../crates/handlers-reports/) |
| [Records and deployments](src/records.rs) | `PUT /api/admin/records/{kind}/{id}`, `GET /api/admin/usage`, `POST /model/new` | [Records](../crates/handlers-records/), [reports](../crates/handlers-reports/), [deployments](../crates/handlers-deployments/) |
| [Subscriptions and pools](src/subscriptions.rs) | `POST /api/admin/subscriptions/{id}/refresh`, `GET /api/admin/pools/{id}/preview` | [Provider, account and pool handlers](../crates/handlers-subscriptions/) |
| [System](src/system.rs) | `GET /healthz`, `GET /api/admin/rum-config` | [Browser monitoring response](../crates/rum-config/src/response.rs) |

Configuration clients use the [versioned OIDC issuer](../crates/handlers-identity/src/managed.rs) and the [per-provider and per-subscription credential routes](src/subscriptions.rs). OIDC returns a numeric revision. Credential reads return presence and an opaque generation. PUT and DELETE check the value returned by GET.

The wildcard model routes dispatch through the [OpenAI operation table](catalog/src/openai.rs) and [provider-native table](catalog/src/native.rs). Each entry gives the allowed HTTP method, path and operation ID. The [LiteLLM table](catalog/src/management.rs) supplies the corresponding entries for the console reference.

Administrator groups apply [require_admin](../crates/extractors/src/administrator.rs). Model handlers accept an authenticated [ModelCaller](../crates/extractors/src/model.rs). Key info and spend logs resolve the caller's key or team scope before reading records.
