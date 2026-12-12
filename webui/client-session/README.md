# client-session

The [console shell](../page-app) calls `current()` for `GET /api/session`. It returns the typed role, team and model grants defined by [wire-session](../../crates/wire-session).

`auth_status` reads the public `GET /api/auth/status`, so the sign-in page can hide recovery sign-in once OIDC reaches gateway admin. [SignIn](../page-signin) calls `bootstrap` to exchange an operator bearer credential at `POST /api/auth/bootstrap`. `logout` ends the session at `POST /api/auth/logout`. The gateway sets or expires the HttpOnly cookie, and the calling page owns navigation and UI state.

The [OIDC settings view](../view-oidc) uses `issuer`, `update_issuer` and `mapping_preview` to manage `/api/auth/config` and test saved group mappings at `/api/auth/mapping-preview`. The typed issuer settings carry the claim name and optional trusted Zitadel organization ID. Only the update accepts a replacement client secret.

The administrator shell reads `rum_config` after sign-in to start browser telemetry for the active identity. [Session requests](src/session.rs)
