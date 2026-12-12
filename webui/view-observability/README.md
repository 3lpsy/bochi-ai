# view-observability

The console's read-only pages. [Routes](../routes) mounts `Requests` at `/requests` (the older
`/requests/<id>` redirects to `?request=<id>`), `Usage` at `/usage` and `Audit` at `/audit`. Names for team, key, model,
account, provider and pool IDs come from [client-records](../client-records); a failed lookup leaves the raw ID and
shows what could not load with a Retry.

- **Request logs**: 50 rows a page from `GET /api/admin/requests`, filtered on the server by search,
  team, model, key, status and a time range (1 hour to all retained, or custom days). A link that
  narrows by key, model, team or request opens over all retained requests, and the count line names
  the range in effect. Live reloads every 5 seconds. A row opens a drawer with the request's facts,
  failure reason and routing decisions, which link the account, pool or provider a step starts with; the drawer lives in `?request=<id>`, so Back closes it.
  Outcome badges come from [request-outcome](../request-outcome).
- **Usage**: daily rows from `GET /api/admin/usage` for a preset or custom UTC date range, picked
  with the kit-form `DateRange` the log uses. The URL holds metric and grouping by code (`metric=spend`, `by=key`). Tiles
  total the range, a [kit-chart](../kit-chart) bar chart plots one metric per day, and a sortable
  table breaks it down by team, key or model with each group's share. Export CSV saves the rows
  behind the page (`usage_csv` guards spreadsheet formulas).
- **Audit log**: `GET /api/admin/audit` newest first, filtered by administrator, resource and
  "Changes only" (on by default). `action_label` turns events into sentences such as
  "Created virtual key"; older pages follow the server's cursor.

Full requests lives at `/requests/full`. The older `/requests?tab=full` links retain their model, user, and capture filters. Conversations open at `/requests/conversations/<id>`; the optional `turn` selects a request. Search runs within the conversation and keeps prompt text out of addresses. The reader keeps the chosen body display across turns. Request details opens over the reader.

The reader shows message roles and joins streaming deltas. Raw payloads use byte-offset pages, including binary and large captures. Archived requests show their storage size and retention dates and can be unarchived here.
