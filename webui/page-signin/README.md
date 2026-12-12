# page-signin

The signed-out pages. [Routes](../routes) renders `SignIn` at `/signin`, where the console shell sends a signed-out visitor, and `Recovery` at `/signin/recovery`.

- `SignIn` reads the public `GET /api/auth/status` through [client-session](../client-session). Its one button goes to `GET /api/auth/login` and names the provider ("Sign in with Zitadel") when the OIDC settings give a display name.
- While no OIDC group maps to Gateway admin (`bootstrap_required`), the card adds a short setup checklist with the bootstrap token form. After that the only way to the token is the quiet "Recovery sign-in" link.
- The bootstrap form posts to `POST /api/auth/bootstrap`, clears the input and opens `/` once the gateway sets the session cookie. A visitor who is already signed in is sent to `/`.
