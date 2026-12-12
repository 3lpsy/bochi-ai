# bochi-ai-handlers-subscriptions

Axum handlers for the administrator's subscription accounts, providers and pools. The [route table](../../routes/src/subscriptions.rs) sets the 256 KiB body limit and supplies the upstream clients. The [API router](../../routes/src/api.rs) enforces administrator authentication and CSRF checks before dispatch.

The connect wizard calls [`connect::start`](src/connect.rs), polls `connect::status` and submits the pasted address to `connect::callback`, which creates the account. `provider_catalog` serves the built-in provider tiles and plans, and `provider_models` lists a provider's upstream models. Re-authentication is the same flow with an `account` target. The handlers pass the administrator identity from the authenticated request to the [subscription service](../subscriptions). `connect::import` takes a credential file for a new account or the account the operator names. `refresh` renews the installed credential. Their replies report the outcome without returning tokens.

`status` returns account health from storage. `probe_quota` contacts the upstream immediately. `set_token` binds a compatible provider API key, and `test_provider` checks the provider using its configured authentication. `preview_pool` reports the account and selection decisions without advancing rotation.

The [managed credential routes](src/managed.rs) read individual enrollment metadata, replace a write-only secret or remove it. Writes check the generation, update the credential and record the administrator’s audit event in the same transaction.
