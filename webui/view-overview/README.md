# view-overview

[Routes](../routes) mounts `Overview` at `/`, the page a signed-in admin lands on.

- Metered spend this month, plus spend, requests, error rate and tokens for the selected traffic window. The `range` query retains the 1h, 6h or 24h window.
- A stacked succeeded/failed bar chart of that window from `GET /api/admin/overview?minutes=...`, drawn with [kit-chart](../kit-chart). Buckets are 5 or 15 minutes or an hour, aligned to the clock.
- Top models and top keys this month, summed from the daily `GET /api/admin/usage` rows by `summary.rs`; keys show their alias from the keys list.
- Subscription headroom from `GET /api/admin/subscriptions/status`: accounts needing sign-in first, then the tightest quota window of each.
