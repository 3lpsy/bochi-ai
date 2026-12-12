# bochi-ai-wire-pools

`SubscriptionPoolConfigData` describes a group of subscription accounts on one provider and plan. Members carry weights and their order supplies priority. `PoolStrategy`, `StaleQuotaPolicy`, the reserve percentage, freshness limit, optional session affinity and metered fallback determine which accounts may be considered.

A settings write calls `SubscriptionPoolConfigData::validate()` through `validator::Validate`. Two members with the same account ID fail validation. The subscription service checks the stored provider, plan and fallback configuration when saving the pool. It loads credentials when resolving a request. [Subscription balancing](../subscription-balancing) consumes the validated policy and current quota readings.

The operator console sends `PoolPreviewParams` and reads `PoolPreviewData`. A missing `account` indicates that selection found no destination. The decision strings describe which accounts were skipped. These contracts also build for WebAssembly.

[`SubscriptionPoolStoreData` and `SubscriptionPoolData`](src/subscription_pool.rs) carry the creation body and returned record. [`SubscriptionPoolUpdateData`](src/subscription_pool_update.rs) replaces the configuration at the version the editor read.
