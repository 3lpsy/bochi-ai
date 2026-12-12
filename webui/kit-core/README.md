# kit-core

The console kit's building blocks. Views compose these instead of styling raw HTML, so every page looks and behaves the same. The classes they emit are styled in `webui/app/assets/kit.css`.

| Component | Use |
| --- | --- |
| `PageHeader` | Breadcrumbs (`Crumb::link`, `Crumb::here`), the 24px title, an `aside` such as a badge, a muted subtitle and right-aligned `actions`. It also sets the browser title to "Title · Bochi". |
| `PageTitle` | Sets the browser title to "Text · Bochi" for pages without a `PageHeader`. Use it, not Dioxus's `Title`, which needs eval and the CSP refuses that. |
| `Id` | A mono identifier, middle-truncated (`vk-3f9a8c…e0d4`), the full value on hover and a copy button that raises a toast. |
| `StatusBadge`, `Tone` | A dot-and-label status pill. `Tone::{Good, Warn, Bad, Neutral}`. |
| `SpendMeter` | Spend over a cap in a cell, "$1.50 / $5.00" above a bar that turns amber at 75% and red at 90%. `share` and `meter_class` give the same for larger meters. |
| `StatCard`, `StatGrid` | A headline number with its label and an optional note, in a grid that keeps two columns on phones. Overview and Usage use them. |
| `Chips` | A short list such as model grants; extra items fold into "+N". |
| `Time` | "5m ago" with the UTC time on hover; `never` sets the text for an absent value. |
| `Disclosure` | A titled block that opens in place, such as Advanced or a reference footer. It draws the kit chevron, never the browser's triangle. |
| `Tabs` | The tab strip of a detail page. The caller keeps the index and renders the panel. |
| `EmptyState`, `ErrorState`, `Skeleton` | No rows (with the create action), a failed load with Retry, and a loading bar. |
| `Icon`, `IconName` | 16px stroke icons in `currentColor`. |
| `ToastRegion`, `use_toaster` | The shell mounts `ToastRegion` once; any view calls `use_toaster().success("Virtual key saved")`. Errors stay until dismissed. |

`copy_text` writes to the clipboard and `now` reads the browser clock, since `Utc::now` has no clock on wasm32. Overlays live in [kit-overlay](../kit-overlay), tables in [kit-table](../kit-table) and form controls in [kit-form](../kit-form).

## Copy rules

- **Create** makes a new record Bochi owns: "Create virtual key", "Create model", "Create provider", "Create user". List headers, empty states and form submits use it.
- **Add** puts something into a collection: "Add member", "Add an account" to a pool, "Add a model" to a grant list, "Add mapping".
- **Connect subscription** is the one exception: it signs in to an account that exists elsewhere.
- Edit is a page's only primary button; Revoke, Delete and Archive live in the More actions menu (`HeaderActions` and `OverflowMenu` in [kit-table](../kit-table)).
- **Pause** and **Resume** stop and restart routing: models and subscription accounts, and a paused model's badge reads Paused. **Disable** and **Enable** stop and restart access: virtual keys and users. Never "Turn off".
