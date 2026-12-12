# view-keys

The virtual keys pages, and the reference for building a resource on the console kit. [Routes](../routes) mounts `Keys { page }` for every [path](../paths) under `/keys`:

| Page | File | What it shows |
| --- | --- | --- |
| `/keys` | `list.rs`, `columns.rs`, `row.rs` | A `DataTable` of `KeyRow`s with search, team and status filters, row actions and a pager. |
| `/keys/new`, `/keys/:id/edit` | `form.rs`, `draft.rs`, `expiry.rs` | One form page in three sections. `KeyDraft::check` reports each problem on its wire field, the same shape as `ApiError::Fields`. A new key's secret opens in a `SecretModal` with a curl snippet. |
| `/keys/:id` | `detail.rs`, `overview.rs`, `settings.rs` | Header with status and actions, key facts, then Overview (spend against the limit, models, credential) and Settings tabs. |

`command.rs` runs rotate, disable, enable and revoke from the list menu or the detail header, each behind a `ConfirmModal`; revoke asks for the alias to be typed. Recent requests on the detail page use the request log's outcome badge from [request-outcome](../request-outcome).

Everything goes through `client-records::keys` and `client-records::lookups` on `/api/admin/keys`, `/api/admin/teams`, `/api/admin/users`, `/api/admin/budgets` and the model catalog. Team and status filters apply to the loaded page; search runs on the server.
