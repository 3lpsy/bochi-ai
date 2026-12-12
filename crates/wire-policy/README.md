# bochi-ai-wire-policy

`TeamPolicyConfigData` defines team traffic limits, retry count, hosted fallback permission and credential filtering. `GatewaySettingsConfigData` defines gateway-wide retention, telemetry, quota polling and credential-expiry alerts.

The policy editor deserializes a team record as `TeamPolicyConfigData` for its evaluator. The management service calls `validator::Validate::validate` on the same type at write time. The gateway reads its RPM, TPM and concurrency limits before dispatch. The credential monitor uses `GatewaySettingsConfigData::quota_poll_minutes` to schedule quota checks.

Both structures fill omitted fields from their defaults and reject unknown fields. A `TeamPolicyConfigData` with `rpm: 0` fails validation. Team membership and fallback eligibility belong to the service handling the request.

[`TeamPolicyStoreData` and `TeamPolicyData`](src/team_policy.rs) carry the creation body and returned record. [`TeamPolicyUpdateData`](src/team_policy_update.rs) replaces the configuration at the version the editor read.

[`GatewaySettingsStoreData` and `GatewaySettingsData`](src/gateway_settings.rs) carry the creation body and returned record. [`GatewaySettingsUpdateData`](src/gateway_settings_update.rs) replaces the configuration at the version the editor read.

Full request capture defaults to off. Its separate archive and prune intervals default to 7 and 30 days. Each accepts 1 through 3650 days. The archive interval cannot exceed the prune interval.
