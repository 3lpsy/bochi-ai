# view-quotas

The Quotas pages of the console, mounted by [routes](../routes) under `/quotas`. Read-only: there is no create or edit page.

- List: one row per subscription account with each window's remaining share as a bar, its reset countdown, the credential's state and when it was last checked. "Check now" asks the provider again. A reset timeline for the week follows.
- Detail (`/quotas/<account>`): that account's windows at full width.

`window_label` turns the provider's window keys (`five_hour`, `seven_day_opus`, `gpt-5/primary_window`) into "5-hour", "Weekly · Opus" and "5-hour · gpt-5".

`windows` and `WindowBars` are public so [view-subscriptions](../view-subscriptions) and the [overview](../view-overview) draw the same bars and labels.
