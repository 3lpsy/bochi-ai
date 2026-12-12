# Gateway database queries

SeaORM queries for the gateway's versioned SQLite records. Handlers authenticate callers, validate request fields and pass resolved key, team and session filters. Queries accept a database connection or an existing transaction. The spend and overview reports open a read transaction so the rows and counts in one response agree.

- `directory` pages keys, teams, users and budgets by ID with exact team, user or key-alias filters.
- `request_logs` pages request summaries by UTC time and ID. Route, model, team, key and outcome search applies before paging. The selected request detail is read separately.
- `spend_report` returns request IDs, creation times and integer microdollars in a numbered page, filtered by the caller's team, key, optional session and inclusive UTC dates. Request time and ID determine the order.
- `usage` reads daily aggregates using the date prefix of the composite record key. Optional team, key and model filters apply before rows leave SQLite.
- `overview` groups request times into round UTC buckets (5 or 15 minutes, or an hour) aligned to the clock, from the bucket holding the window's start through the current one, and includes empty intervals. It counts subscription records in the same snapshot.
- `page` searches record IDs and JSON configuration text before applying the offset and limit in descending ID order. `unsettled` uses an ascending ID cursor to resume recovery while completed reservations disappear from subsequent reads.
- `expire` removes expired login attempts, sessions or stored Responses. `prune_before` drops request and daily-usage history before the configured UTC cutoff in batches of 500.

Versioned writes and encryption belong to [the record store](../record-store/README.md). Queries return typed reports or record documents and propagate database errors without including request data.

When a subscription provider changes its OAuth identity, `subscription_accounts_for_provider` reads matching accounts in batches of 128 ordered by ID. The catalog writer retires their old enrollments in the same transaction as the provider change.
