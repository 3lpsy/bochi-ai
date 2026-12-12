# Process logging

The [server executable](../server/src/main.rs) calls [init](src/subscriber.rs) once to install the tracing subscriber. The `bochi_ai=info` filter includes gateway request events, startup and background-task failures.

The router's request log opens one span per request with its route template and, with trace export on, its `trace_id`; [traced units](../trace-context/) add `op`, `team_id` and `model`. Every line logged inside carries those fields.
