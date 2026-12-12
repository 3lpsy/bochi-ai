# format

Turns stored values into text people read. Every console view uses it, so a measure reads the same on every page.

- `money` shows microdollars as USD with two decimals, or four below one cent. `charge` is the cost wherever a request or group is shown: "Plan" (title `PLAN_NOTE`) when a subscription covered it, else `money`.
- `relative_time` gives "5m ago" or "in 3d" and falls back to the date after a month. `absolute_time` is the UTC form for tooltips.
- `EMPTY` ("—") and `or_empty` stand in for absent values. `label` turns wire enums such as `team_admin` into "Team admin".
- `number` groups thousands; `count(n, "account", "accounts")` adds the right noun. `usd_from_micros` and `parse_usd_micros` convert money inputs without losing a microdollar.
- `field_text` and `text_value` present JSON record fields for the generic directory pages until they move to the console kit.
