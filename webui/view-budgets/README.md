# view-budgets

The Budgets pages of the console, mounted by [routes](../routes) under `/budgets`.

A budget is a named monthly policy: a hard cap and an alert threshold in USD. Keys and teams cite it, and it caps each of them on its own, so a budget's use is its closest key or team.

- List: name over ID, period, cap, alert threshold, what it applies to and the highest use as a bar, with search and an Active/Archived filter. Recent alerts follow the table.
- Detail: Test a charge (a drawer that asks the gateway whether a request of a given cost would pass), Archive or Restore and Edit, then the keys and teams it caps, each with spend against its cap.
- Create and edit: ID (create only), name, cap and alert threshold. The period is always monthly.
