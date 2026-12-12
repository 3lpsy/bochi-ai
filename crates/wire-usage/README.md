# wire-usage

The reporting handlers and [browser reporting client](../../webui/client-usage) share the URL query types `RequestLogListParams`, `UsageListParams`, `TrafficOverviewParams`, `SpendReportParams` and `BudgetPreviewParams` as well as their JSON responses.

| Endpoint | Response | Units and scope |
| --- | --- | --- |
| `/api/admin/requests` | `RequestLogListData` with paged `RequestLogSummaryData` items and `RequestLogTotalsData` | Selected request ID, model, team, HTTP status and duration in milliseconds; token, microdollar and plan-request sums over every match |
| `/api/admin/usage` | `UsageReportData` with daily `DailyUsageData` entries | UTC dates, per-team/key/model tokens and integer microdollars |
| `/api/admin/overview` | `TrafficOverviewData` and `TrafficBucketData` | A window in minutes, UTC bucket starts, request/success counts and total spend in microdollars |
| `/api/spend` | `SpendReportData` with paged `SpendEntryData` items | Request creation time, key ID and integer microdollars under the caller’s scope |
| `/spend/logs/v2` | `SpendLogListData` with paged `SpendLogData` entries | LiteLLM-compatible `startTime` and USD spend under the caller's scope |

A usage row defaults missing numeric counters to zero for older aggregates. Request metadata unavailable on a historical spend log stays null.

`BudgetPreviewParams` supplies a key and a hypothetical charge in microdollars to `/api/admin/budget-preview`. `BudgetPreviewData` returns the key and team totals for settled spend, active holds and effective hard limits. A null limit means the scope has no hard cap.
