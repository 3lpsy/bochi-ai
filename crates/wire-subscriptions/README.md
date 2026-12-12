# bochi-ai-wire-subscriptions

`SubscriptionAccountConfigData` is an account's public name, provider ID, plan and enabled state. The management service calls `SubscriptionAccountConfigData::validate()` through `validator::Validate` and checks the referenced provider inside its transaction.

A credential file is imported through the connect flow, which checks the account's identity, so the wizard and the account page share one path. A refresh returns `SubscriptionRefreshData`.

A manual quota probe returns a `SubscriptionQuotaData`. The monitor returns `Vec<SubscriptionStatusData>` with `QuotaWindowData` readings. A window's reset is a Unix timestamp in seconds. `SubscriptionStatusData::is_signin_required` covers both missing credentials and a monitor-reported need to sign in again. The console uses the same predicate in its account summary and quota view. A missing provider leaves the optional `SubscriptionHealthData` absent.

[`SubscriptionAccountStoreData` and `SubscriptionAccountData`](src/subscription_account.rs) carry the creation body and returned record. [`SubscriptionAccountUpdateData`](src/subscription_account_update.rs) replaces the configuration at the version the editor read.

`GET /api/admin/subscriptions/{id}/credential` returns `{configured, generation}` for the individual account. PUT sends the observed `generation` and a provider credential JSON object in `credential`. DELETE takes `?generation=`. Manual import or OAuth enrollment changes the generation. Automatic token refresh preserves it. A stale generation returns 409. A missing account returns 404. [Enrollment contracts](src/enrollment.rs)
