# OIDC client

Discovers a configured HTTPS issuer, builds its PKCE authorization URL and exchanges the code using the token endpoint's supported client-authentication method. The authenticated UserInfo response supplies the subject and group claims. The resulting identity carries its verified issuer so [access](../access/README.md) can bind the session to the active configuration.

The client disables redirects for authenticated requests and bounds provider response sizes and timeouts. [Identity handlers](../handlers-identity/README.md) bind the callback to the initiating browser.

## Zitadel project roles

For a UserInfo claim containing a string array, set `groups_claim` to its name and leave `zitadel_organization_id` unset. For Zitadel project roles, set `zitadel_organization_id` to the ID of the organization that grants access. Set `groups_claim` to `urn:zitadel:iam:org:project:<project-id>:roles` for a specific project, or `urn:zitadel:iam:org:project:roles` for the client’s own project.

Bochi reads only that claim. It accepts a role map or an array of role maps and matches the organization ID inside each role. For example, a claim value of `{"operator":{"220":"example.org"}}` supplies the group `operator` when the configured organization ID is `220`. Configure Bochi’s group mappings to assign that group a console role and optional team. [Zitadel role claims](https://zitadel.com/docs/apis/openidoauth/claims#reserved-claims)

To request project-qualified roles through UserInfo, include `openid`, `urn:zitadel:iam:org:projects:roles` and `urn:zitadel:iam:org:project:id:<project-id>:aud` in the configured scopes. [Zitadel reserved scopes](https://zitadel.com/docs/apis/openidoauth/scopes#reserved-scopes)
