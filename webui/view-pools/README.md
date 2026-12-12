# view-pools

[Routes](../routes) mounts `Pools` at `/pools`, with create, detail and edit pages under it. A pool balances subscription accounts of one provider and plan as a single model target, `pool:<id>`.

- **List**: name with a copyable ID, provider, plan, balancing strategy, account count and fallback.
- **Form**: provider (subscription kinds only) and plan from `SubscriptionPlan::offered_by`, a members table with order, weight and removal, and a picker that offers only accounts on that provider and plan, as the gateway requires. Balancing takes the strategy, reserve, freshness in minutes (stored as seconds), unknown-quota handling, session affinity and a metered fallback provider.
- **Inline**: `PoolCreate` runs the form inside another page's drawer and returns the new ID, for the model form.
- **Detail**: members with credential state and the tightest quota window from `/api/admin/subscriptions/status`, a routing preview from `GET /api/admin/pools/{id}/preview` that does not move the rotation, and the saved settings.

`draft.rs` converts the typed form into `SubscriptionPoolConfigData` and names each problem by wire field. Styles live under `Pools` in `webui/app/assets/gateway.css`.
