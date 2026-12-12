# client-records

Typed clients for the console's admin routes. Each result carries the persisted revision, and edits and deletes send the revision the operator saw.

Provider, model, subscription, pool, policy and settings modules expose typed list, create and update methods; models, providers, subscriptions and pools also have `get`, `choices` and `remove`. Teams, users and budgets have their own modules, and [membership writes](src/memberships.rs) carry both the team and user revisions.

The [key client](src/keys.rs) issues, updates, rotates and revokes virtual keys through the native administrator routes.

[Provider credentials and connection tests](src/providers.rs), [subscription enrollment and quota checks](src/subscriptions.rs) and [pool previews](src/pools.rs) share the same HTTP client. [Presets](src/presets.rs) lists the model presets. [Providers](src/providers.rs) also reads the provider catalog and a provider's upstream models. [Connect](src/connect.rs) starts a subscription sign-in, polls its status and sends the pasted callback.
