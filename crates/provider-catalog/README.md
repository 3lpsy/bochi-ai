# bochi-ai-provider-catalog

The built-in provider tiles, the official CLI OAuth clients for subscription kinds, and the
models a subscription serves when it has no listing Bochi can read, with their limits over that
sign-in. `unlisted_entry` names the tile of a vendor that documents no model listing, matched by the endpoint's host.

Callers:
- `bochi-ai-subscriptions` signs in with `oauth_client` and falls back to `built_in_models`.
- `bochi-ai-handlers-subscriptions` serves `entries` at `GET /api/admin/provider-catalog`.

It holds data only: no I/O and no storage.
