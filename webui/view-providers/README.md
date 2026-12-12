# view-providers

[Routes](../routes) mounts `Providers` at `/providers`, with create, detail and edit pages under it. Records go through the provider client in [client-records](../client-records).

- **List**: name with a copyable ID, the catalog type the record matches (same kind and base URL), endpoint, access, billing and status. Row actions test the connection, set an API key and delete.
- **New**: catalog tiles from `/api/admin/provider-catalog`. Subscription tiles open the connect wizard in [view-subscriptions](../view-subscriptions), because signing in creates the provider and its account. Other tiles open `/providers/new/<catalog-id>` and prefill the form by kind and auth style. An API key typed there is stored after the record is created.
- **Detail**: test connection, set API key, whether a key is stored, and a Models tab from `/api/admin/providers/{id}/models` that says whether the list came from the provider or the built-in catalog.
- **Inline**: `ProviderCreate` runs the API tiles and form inside another page's drawer and returns the new ID; the model form uses it when no provider exists.
- **Edit**: the same form. Subscription kinds keep their fixed endpoint; only an OAuth client override sits under Advanced.

`draft.rs` turns the typed form into a `ProviderConfigData` and names each problem by wire field, so the form shows client and server errors the same way. Styles live under `Providers` in `webui/app/assets/gateway.css`.
