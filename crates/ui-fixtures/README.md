# bochi-ai-ui-fixtures

Emits deterministic `uishot` JSON fixture bundles built directly from `bochi-ai-wire-*` DTOs, so
local web UI previews and screenshot captures run against the compiled preview WASM bundle without
a server or database.

## CLI

```text
bochi-ai-ui-fixtures --list              # print scenario names, one per line
bochi-ai-ui-fixtures --scenario <name>   # print one scenario as JSON
bochi-ai-ui-fixtures [--all]             # print the full schema v1 fixture bundle
```

## Scenarios

- `default`: signed-in gateway admin with populated overview, keys, models, providers, pools,
  policies, subscriptions, budgets, teams, users, observability/captures, and OIDC data.
- `empty`: signed-in gateway admin with empty collections and zeroed usage totals.
- `signed-out`: OIDC sign-in available while `/api/session` and protected routes return HTTP 401.
- `bootstrap`: fresh install bootstrap checklist shown on `/signin` with OIDC enabled.
- `oidc-disabled`: OIDC sign-in disabled on `/signin`, directing visitors to recovery sign-in.
- `auth-error`: `/api/auth/status` returns HTTP 503 on `/signin`.
- `session-error`: `/api/session` returns HTTP 503 on console load.
- `error`: session loads while data endpoints return HTTP 503 with the gateway error envelope.
- `member`: signed-in `Member` role viewing the personal `My access` page.
- `team-admin`: signed-in `TeamAdmin` role viewing `My access` and team spend requests.

## Callers

- `forge-ci uishot` (`webui/shots.toml`) and local preview tooling (`just cargo-ui-build-preview`).
- Unit tests verifying every scenario serializes cleanly from `bochi-ai-wire-*` types.
