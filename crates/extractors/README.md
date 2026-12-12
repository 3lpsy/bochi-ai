# bochi-ai-extractors

Axum authenticates API callers here before dispatch. `ModelCaller` resolves OpenAI bearer, Anthropic and Gemini credentials to a scoped virtual key. `Administrator` resolves an operator session or bootstrap bearer, applies same-origin checks to session writes and checks the admin role.

The route registry installs `require_admin` around protected routes. That middleware passes the authenticated operator ID to subscription enrollment and private telemetry configuration. Model handlers use `ModelCaller` as a parameter. Socket turns and spend reservations still recheck current grants inside their domain operations.

`client_name` reduces a caller's user agent to a short product name for the request log.
