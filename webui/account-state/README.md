# account-state

One vocabulary for a subscription account's state, shared by Subscriptions, Quotas, Pools and the
overview so the same account never reads two ways.

- `Credential`: whether the sign-in works. Connected, Expires in 2d, Refresh failed,
  Sign-in required or Status unknown.
- `Routing`: whether the router would pick the account now. Ready, Cooling down, Quota spent,
  Paused, Not routing or Routing unknown.
- `summary` folds both into the one badge a table row has room for: a credential problem first,
  then Paused, Cooling down, Quota spent, an expiry warning, and Ready.

Each takes the monitor's `SubscriptionStatusData` (`None` when the account has none), whether the
status read succeeded and whether the account is enabled. Tones come from
[kit-core](../kit-core).
