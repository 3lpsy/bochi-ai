# Gateway access

`Access` verifies virtual keys and console sessions. It reads live team, user and key grants before a model request. `reserve` checks the key binding and grants again under the same write lock that holds a request's estimated charge. Rotation, revocation, expiration or a changed team can therefore stop a previously authorized request before dispatch. `raise` repeats those checks when a request leaves its plan account for a metered fallback.

Console sessions store a digest of the cookie token, the expiry and the issuer configuration revision. Each authenticated read checks that revision, the stored user and the current group mappings. Cookie-authenticated writes also check the request origin and application header. Bootstrap credentials are compared by digest and can issue a fifteen-minute session. OIDC sessions require an authenticated subject from the configured issuer.

`ReadScope` constrains key information and spend reports to the active credential or administered team. `preview_budget` reads current spend, open reservations and both effective limits in one transaction.

[Identity handlers](../handlers-identity/README.md) own the OIDC callback and session cookies. [Key handlers](../handlers-keys/README.md) own issuance, rotation and revocation routes. [Accounting](../accounting/README.md) maintains the spend ledger.
