# view-oidc

[Routes](../routes) mounts `Oidc` at `/oidc` for the gateway admin. It uses the [identity client](../client-session) to read and save `/api/auth/config`, including the issuer, client ID, scopes, optional private CA and ordered group-to-role mappings. For a Zitadel project-role claim, enter the exact trusted organization ID beside the claim name. [Claim and scope settings](../../crates/oidc/README.md#zitadel-project-roles)

The form only submits a client secret when the operator enters a replacement and clears the password field on submit. Its preview posts group claims to `/api/auth/mapping-preview` and displays the role and team from the saved configuration.
