# paths

The console's URL scheme. Every resource has four pages:

| Page | Path |
| --- | --- |
| list | `/<slug>` |
| create | `/<slug>/new` |
| detail | `/<slug>/<id>` |
| edit | `/<slug>/<id>/edit` |

`Resource` names each resource once (slug, plural and singular nouns) and builds those paths with the ID percent-encoded. [routes](../routes) parses the slug into a `Resource`, turns the rest into a `Page` and hands both to the resource's view. Views link and navigate with `Resource::Keys.detail(id)` instead of formatting strings, so the routes crate stays the only place that knows the scheme. `Requests` and `Quotas` are read-only, with no create or edit page.

Record IDs never collide with these pages. The gateway refuses `new` as the ID of a new record, and serves the console for any path that is not a bundle file, so an ID with a dot (`qwen3.8-27b`) loads its page. Forms check an ID with `id_problem` before they send it.

Detail-page tabs live in `?tab=<slug>` through `tab_index` and `tab_value`, so refresh and shared links keep the tab.
