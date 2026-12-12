# client-usage

[Overview](../view-overview) calls `overview(minutes)` for traffic totals and buckets at `/api/admin/overview`. The [usage view](../view-observability) calls `usage(start, end)` with inclusive UTC dates at `/api/admin/usage`.

`request_logs` takes request ID, search, team, outcome and page filters. Selecting a request calls `request_detail` with its ID. `audit_events` follows the exclusive event cursor returned by the previous page. [Report requests](src/reports.rs)

`spend(page, page_size)` reads a page from `/api/spend` for the authenticated [team admin](../page-app). The server determines the team scope from the caller's session.

The [captures client](src/captures.rs) searches retained request and response bodies, reads their storage totals, and unarchives an individual capture. Search terms travel in the POST body. Each result page carries a continuation cursor. `body` reads request or response bytes at an offset returned by the server.

The [budget view](../view-budgets) calls `budget_preview` at `/api/admin/budget-preview` to check one estimated charge against a key and its team. These endpoints use the shared [wire-usage](../../crates/wire-usage) response types.
