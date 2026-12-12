# kit-chart

Charts for the console kit. Views pass display-ready bars; the chart picks the axis.

- `BarChart { label, bars, unit, series }` draws one bar per `Bar` with y gridlines, 3 to 6
  round tick labels and x labels at the first, middle and last bar. Hovering a bar shows a
  tooltip with its label and exact value.
- `Bar { label, value, secondary }`: `secondary` stacks above `value`. Pass
  `series: Some(("Succeeded".into(), "Failed".into()))` to colour and name the two parts; without
  `series` a bar is one colour and its tooltip shows the sum; with it the tooltip lists both parts and the total.
- Colour rule: bars are `--chart-neutral` and brighten to `--chart-neutral-hover` under the pointer; only failures (the second series) are `--bad`, so red always means something failed.
- `Unit::Count` prints 1,250, 42k and 3.4M on the axis and exact counts in tooltips; `Unit::Money`
  reads microdollars and prints USD.
- `nice_ticks(max)` is the axis rule: steps of 1, 2 or 5 times a power of ten from zero past `max`.

`label` is the chart's accessible name. Styles live in `webui/app/assets/observe.css`.
Callers: the overview in [view-overview](../view-overview) and usage in
[view-observability](../view-observability).
