# Bochi AI

Bochi AI serves a model API and a Dioxus operator console from one HTTPS origin. Applications use virtual keys. Operators configure model aliases, provider projects, subscription pools, team grants, budgets and routing policies in the console. SQLite holds the configuration, credential envelopes, request history and usage.

## Find an endpoint

Start in [routes/](routes/). Its Axum registrations give the method, complete path and handler. The [API assembly](routes/src/api.rs) shows which groups require an administrator. For a console URL such as `/teams`, start in [webui/routes](webui/routes/) instead.

| Request | Registration | Follow the request |
| --- | --- | --- |
| `POST /v1/responses`, `GET /v1/realtime` | [Model API and WebSockets](routes/src/inference.rs) | [HTTP forwarding](crates/handlers-inference/src/requests.rs) and [WebSocket upgrade](crates/gateway/src/websocket/upgrade.rs) |
| `POST /team/new`, `GET /key/list` | [Directory](routes/src/directory.rs) | [Team and membership writes](crates/handlers-directory/src/lifecycle.rs) and [filtered directory queries](crates/queries/src/directory.rs) |
| `POST /key/rotate`, `GET /api/auth/callback`, `GET /spend/logs/v2` | [Keys, identity and spend](routes/src/access.rs) | [Virtual-key lifecycle](crates/handlers-keys/), [console sign-in](crates/handlers-identity/) and [scoped spend reports](crates/handlers-reports/) |
| `POST /api/admin/subscriptions/import`, `GET /api/admin/pools/{id}/preview` | [Subscription management](routes/src/subscriptions.rs) | [Credential enrollment](crates/handlers-subscriptions/), [refresh and quota monitoring](crates/subscriptions/) and [pool selection](crates/subscription-balancing/src/select.rs) |
| `POST /model/new`, `PUT /api/admin/records/{kind}/{id}`, `GET /api/admin/overview` | [Deployments, records and reports](routes/src/records.rs) | [Deployment configuration](crates/handlers-deployments/), [versioned edits](crates/handlers-records/) and [traffic aggregation](crates/queries/src/traffic.rs) |
| `GET /healthz`, `GET /api/admin/rum-config` | [System endpoints](routes/src/system.rs) | [Browser monitoring configuration](crates/rum-config/) |

The [route catalog](routes/catalog/) lists native Bochi operations, OpenAI and provider routes, and external management adapters. The model gateway matches the HTTP method and path before selecting an upstream. [Extractors](crates/extractors/) authenticate the caller. [Guards](crates/guards/) check role and model grants.

[Record storage](crates/record-store/) owns SQLite transactions, version checks and encryption. [Queries](crates/queries/) owns pagination, spend history and aggregation.

## Shared JSON contracts

Handlers and Dioxus clients import the same resource contracts. For example, `ProviderStoreData` carries an ID and provider configuration, `ProviderUpdateData` carries the expected version and replacement configuration, and `ProviderData` adds the assigned incarnation and version. Query-string types end in `Params`. The [typed HTTP client](webui/client/src/http.rs) serializes request bodies and URL parameters separately and decodes responses that implement `ResponsableData`.

| Crate | Contracts |
| --- | --- |
| [wire-audit](crates/wire-audit/) | Operator events, affected resource revisions and history cursors |
| [wire-meta](crates/wire-meta/) | Record envelopes, optimistic versions, pagination inputs, identifiers and HTTP error bodies |
| [wire-directory](crates/wire-directory/) | Team membership, directory listing and team and user lookup |
| [wire-keys](crates/wire-keys/) | Virtual-key edits, lookup, rotation and batch revocation |
| [wire-models](crates/wire-models/) | Model aliases, resource ownership, prices and limits |
| [wire-policy](crates/wire-policy/) | Request policies, fallback permissions and gateway settings |
| [wire-providers](crates/wire-providers/) | Provider definitions and authentication modes |
| [wire-subscriptions](crates/wire-subscriptions/) | Subscription accounts, expiry and quota windows |
| [wire-pools](crates/wire-pools/) | Pool membership, balancing strategies, reserves and affinity |
| [wire-session](crates/wire-session/) | Console roles, sessions and OIDC settings and mapping previews |
| [wire-rum](crates/wire-rum/) | Browser monitoring configuration returned to the signed-in console |
| [wire-usage](crates/wire-usage/) | Traffic summaries, spend, usage rows and budget previews |

## Run the gateway

Unpack the Linux bundle in an empty directory and copy `config.example.toml` to `config.toml`. Paths in the configuration resolve relative to that file. For a new local instance, create its keys and a certificate for localhost.

```sh
umask 077
mkdir data && (
    set -Ce
    openssl rand -base64 32 > data/storage.key
    openssl rand -base64 36 > data/bootstrap.token
    openssl req -x509 -newkey rsa:3072 -nodes -days 30 \
        -subj /CN=localhost -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1' \
        -keyout data/server.key -out data/server.crt
)
bin/bochi-ai-server --config config.toml
```

Open `https://localhost:8443` with the certificate trusted and sign in using the bootstrap token. For a shared installation, set the public origin, listener and TLS identity to match its HTTPS address. Protect the bootstrap token as an administrator credential. Run one server process per database. After a crash it settles interrupted requests at the reserved estimate. Back up the storage key and SQLite database together using a consistent snapshot. The storage key decrypts saved credentials and retained Responses.

1. In Providers, register an HTTPS API base and its authentication method. For subscriptions, add an account, configure the provider-issued OAuth client ID and its registered callback URL or import a credential JSON file, then add compatible accounts to a pool.
2. In Models, give the provider or pool an alias. Set token limits, request timeout and prices. In Teams, grant the alias to a team and attach its budget and policy.
3. Generate a virtual key for the team. Use it as the bearer credential for `/v1/models` and `/v1/chat/completions`, or select it in the playground. Request logs show the chosen account and usage. The console's API reference lists supported methods and paths.
4. For OIDC sign-in, register the public origin's `/api/auth/callback` with the issuer, configure the client and preview its group-to-role mappings in the console.

## Routing and metering

Shared deployments serve stateless inference. To use provider-side files, batches, assistants or other project-scoped resources, dedicate an upstream project and its provider credential to one team, then set the model's resource team. Resource routes accept `X-Bochi-Model` where the API has no model field. Organization operations require an administrator and a separate configured organization provider.

Subscription pools support earliest quota reset, most remaining allowance, weighted round-robin and priority order. Each pool controls reserves, quota freshness, session affinity and metered fallback. Send a stable, nonsecret label in `X-Bochi-Session` to use affinity. Both the pool and the team's policy must permit a metered fallback.

Metered aliases use configured token prices and optional flat request charges. The gateway reserves against the key and team budgets before forwarding to a metered provider and records the result on completion. A request a subscription account serves reserves nothing. Before a retry moves it to the pool's metered fallback, the gateway holds the full estimate; if the budgets cannot hold it, the request is refused with the budget error and the fallback is not called. The estimate bounds the prompt by the request body, or by the model's input limit when the body references remote media, documents or tools the provider runs. Provider charges accrued later by stored resources or asynchronous jobs require separate upstream spending controls. Request logs keep routing and usage metadata. Opt-in Responses storage encrypts bounded continuation data for up to 30 days.

**Full request logging** is off by default. An administrator can enable it in Gateway settings, choose when to compress captures and when to delete them, and set shorter intervals on individual models. In Requests, administrators can search captured text, filter by user or model, follow a conversation and restore a compressed request. Restoring resets its archive timer up to the original deletion date. The storage totals measure encrypted payload bytes in SQLite. Freed pages are available for reuse. Large bodies spill into encrypted temporary storage and the reader fetches them in pages. Interrupted transfers identify the portion the gateway received.

The **Audit log** records administrator operations and committed configuration revisions. Events share an operation ID, including a rejected write’s HTTP outcome. The audit page and `GET /api/admin/audit` read history with a stable cursor. Credential values and request bodies stay out of the ledger.

## Build from source

Install the Rust toolchain pinned in `rust-toolchain.toml`, its `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.125, Just, Node.js, curl and GNU tar. On Linux, build the gateway and console together with:

```sh
just public-package
```

The archive and its SHA-256 checksum land in `CARGO_TARGET_DIR` (default `target/`). Extract it and run `bin/bochi-ai-server --config config.toml` from the extracted directory after supplying your configuration and keys.

For development, `just public-build` builds the server, `just public-ui-build` writes the console to `dist/` (or `BOCHI_WEB_OUT`), and `just public-test` runs the Rust and browser telemetry unit tests. The browser build downloads the hash-pinned SDK from npm. Set `npm_config_registry` to use a different HTTPS registry.

## Container deployment

The image runs as UID and GID 10001. Mount a writable volume at `/data` and the gateway configuration at `/etc/bochi-ai/config.toml`. Mount the TLS, storage and bootstrap key files with read access for UID 10001. In the mounted configuration set the public origin to the gateway's HTTPS address and use these container paths:

```toml
listen = "0.0.0.0:8443"
public_origin = "https://gateway.example"
database = "/data/gateway.sqlite"
web_root = "/usr/local/share/bochi-ai/web"
master_key_file = "/etc/bochi-ai/secrets/storage.key"
bootstrap_token_file = "/etc/bochi-ai/secrets/bootstrap.token"
tls_certificate = "/etc/bochi-ai/secrets/server.crt"
tls_private_key = "/etc/bochi-ai/secrets/server.key"
```

## Traces

Off unless `telemetry.tracing.enabled`. To turn it on a deployment sets the table or its
variables:

```toml
[telemetry.tracing]
enabled = true
endpoint = "https://collector.example.com/v1/traces"
headers_file = "/run/secrets/bochi-otlp-headers.json"
```

- `endpoint` is the complete OTLP/HTTP traces URL. The exporter adds no path, sends protobuf
  over HTTPS only, follows no redirect and uses no proxy.
- `headers_file` is a JSON object such as `{"Authorization": "Basic ..."}`: at most 16 headers
  and 8192 bytes, a regular file no other user can read. It is the only place a collector
  credential goes.
- `sample_rate` (default `0.1`) is decided here; a caller's sampled flag cannot raise it.
- A bad setting stops the start. A collector that is down does not: spans queue (256), are
  sent in batches of 32 with a two-second deadline, and are dropped and counted beyond that.
- A span is one of: `http.request.handle`, `database.query`, `auth.key`, `auth.session`,
  `gateway.route`, `gateway.socket`, `usage.reserve`, `usage.settle`, `request_log.capture`,
  `model.*`, `provider.*`, `oauth.*`, `oidc.*`, `worker.subscriptions`, `worker.retention`,
  `startup.migrations` and `startup.recover`. A streamed model reply keeps its `model.*` span
  open until the stream ends, and a stream the client drops is marked cancelled.
- Only a `compatible` upstream and the OpenID provider receive a `traceparent`; subscription
  vendors do not.
- With tracing on, each request's log lines carry `trace_id` and each response a `traceparent`.
- `[log]` sets when a line warns of slowness: `slow_request_ms` (default 1000, to response
  headers), `slow_query_ms` (200) and `slow_outbound_ms` (30000); 0 never warns, and the
  `BOCHI_LOG_SLOW_*_MS` variables override them. Slow statements and calls warn with tracing off.

## Release

A release is a merge of `master` into the protected `release` branch, never a hand-pushed tag. The release check requires a green master run and a new workspace version. The `server` release then publishes the signed `bochi-ai` image on its `latest` channel. Deployments that follow `latest` roll to the new digest.
