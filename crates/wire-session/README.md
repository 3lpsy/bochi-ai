# wire-session

The gateway and Dioxus console share the JSON identity returned by `GET /api/session` and successful operator bootstrap. `ConsoleSessionData` contains the user ID, role, optional team ID and sorted model grants.

`ConsoleRole` serializes as `member`, `team_admin` or `gateway_admin`. The access layer builds the principal from the authenticated session. The [browser session client](../../webui/client-session) decodes it and [page-app](../../webui/page-app) chooses the permitted display. Cookies, provider group claims and expiry belong to the server's stored session.

`OidcIssuerConfigData` and `OidcGroupMappingData` describe public console issuer settings. Set the optional `zitadel_organization_id` with a reserved project-role `groups_claim` to select grants issued by that organization. Omitting it selects the string-array claim format. Only the update document accepts a replacement client secret. Mapping preview returns the matched role, team and group, or nulls when no rule applies.

The managed issuer at `/api/admin/oidc` returns `{incarnation, version, config, client_secret_configured}`, or 404 before configuration. The incarnation identifies one registration across edits. Deleting and recreating the issuer gives it a new incarnation. PUT sends `{version, config, client_secret?}`. Use zero to create and the observed revision to replace. Supply the secret on creation or when changing issuer or client ID. DELETE takes `?version=` and removes settings and secret together. A stale revision returns 409. [Managed issuer contracts](src/managed_issuer.rs)
