# Gateway reporting handlers

The console uses `/api/admin/usage` for daily token counts and spend by key, team and model. The usage handler validates the UTC date range and filter identifiers. `/api/admin/overview` accepts a rolling window of one to 1,440 minutes and returns at most twenty traffic buckets.

`/api/spend` resolves the caller before querying. It returns integer microdollars and explicit key IDs. The `/spend/logs/v2` adapter converts the same result to USD and LiteLLM field names. Virtual keys can read their own requests, team administrators can read requests for their team, and gateway administrators can filter the full history. Request order, pagination, optional session IDs and dates are applied by [the query crate](../queries/README.md).

`/api/admin/budget-preview` calculates whether the given estimate fits the key and team budgets, including current spend and outstanding reservations. It requires a gateway administrator and leaves the ledger untouched. The Dioxus console and these handlers use [the same report types](../wire-usage/README.md).

`GET /api/admin/requests` returns request summaries newest first. Gateway administrators can search request history, filter by team and outcome, or look up an exact request ID.

`GET /api/admin/audit` reads the operator ledger newest first. Its exclusive `before` cursor supports paging through events while new writes arrive.
