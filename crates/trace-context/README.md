# bochi-ai-trace-context

Names the units of work worth a span and carries their trace context across asynchronous work.
It installs no provider, exporter, worker or network client: until `bochi-ai-telemetry` does,
every span here is a no-op and only the `tracing` side remains.

- `Operation`: the fixed vocabulary (`auth.key`, `gateway.route`, `model.chat`,
  `usage.settle`, `worker.retention`, ...). A span's name is always one of these, never text
  from a request, a key or a provider. `Operation::for_model_path` names a model call by the
  kind of endpoint it asks.
- `operation(name, future)` and `operation_result(name, future)`: one span around a unit. The
  second marks the span failed when the unit returns `Err`. A unit that is dropped before it
  ends is marked cancelled.
- `Unit::new(name).with_model(..).with_team(..).with_destination(..).with_job(..)`: the same
  with the attributes a span may carry. Values are checked: an id, a model name, a provider
  kind or a count, never free text.
- `Unit::open()`: a unit whose end is not one future's, such as a streamed reply. `within`
  runs part of its work in its span, `finish` ends it, and dropping it marks it cancelled.
- An outbound unit (`model.*`, `provider.*`, `oauth.*`, `oidc.*`) is a client span that names
  its destination's kind (`openid` or a provider kind), never its host. Inside it
  `note_status(code)`, `note_resends(count)`, `note_peer(host, path)` and
  `note_upstream_code(code)` record what its one closing line says: `outbound call finished`
  at debug, or a warning when it failed, was not answered as asked (`Operation::is_answer`),
  was dropped or took longer than `set_slow_outbound_threshold`. A refusal alone leaves the
  span unset; the caller's `Err` fails it. `traceparent()` is the header that continues the trace
  at a service that reads it.
- Each unit also opens a `tracing` span with `op` and, when known, `trace_id`, `team_id`,
  `model` and `run_id`, so every line logged inside carries them.
- `parent(headers)`: the validated W3C `traceparent` of a request, without baggage.
- `current_identity()`: the trace and span ids of the current context, for log lines.
- `Carried::current()` and `run(future)`: the current trace context and `tracing` span, kept
  for work that runs after the request moved on (settlement, queued capture writes, a
  WebSocket served after its upgrade). `in_current_context(future)` is the same for now.
- `database_query(elapsed)`: a `database.query` span under the current one, and a warning with
  no statement in it when the query took longer than `set_slow_query_threshold`.
- `count_statements(future)`: how many statements a unit ran and how long they took.
- `note_actor(id)`, `note_team(id)`: who asks and which team pays, on the current span.

Never pass a key, a prompt, a completion or a header to anything here.
