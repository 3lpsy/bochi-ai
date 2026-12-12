# Console identity handlers

The [routes crate](../../routes/README.md) mounts these Axum handlers for console login, callbacks, session inspection, bootstrap and logout. The public `GET /api/auth/status` says only whether OIDC sign-in works and whether the bootstrap token is still the only way to reach gateway admin. Issuer configuration and mapping preview require a gateway administrator.

Login sets an HttpOnly, Secure browser binding cookie and saves a five-minute, single-use PKCE attempt. The callback checks that binding, consumes the attempt and reads its issuer configuration and encrypted client secret in one database snapshot. A changed provider revision invalidates the attempt before exchange. A successful exchange returns a host-only session cookie and clears the login binding.

Configuration reads return the public issuer settings. Changing the issuer or client ID requires a replacement secret. The settings and encrypted secret are written in one transaction. Mapping preview evaluates the saved group rules against live user and team grants.

[OIDC](../oidc/README.md) performs discovery and verifies the subject through authenticated UserInfo. [Access](../access/README.md) issues and checks sessions. The console shares [typed configuration and preview responses](../wire-session/README.md) with these handlers.

The [managed issuer](src/managed.rs) checks the caller’s expected revision under the same database lock used for writing the settings and encrypted client secret. Deleting the issuer also invalidates active OIDC sessions and pending sign-ins.
