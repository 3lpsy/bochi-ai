# bochi-ai-webui-request-outcome

How the console labels one gateway request: `badge` turns the recorded outcome, or the HTTP status when no outcome was recorded, into a tone and a label, and `explanation` says why a refused or failed request ended as it did. `OutcomeBadge` renders the badge.

Callers: the request log and its drawer (`view-observability`) and a key's recent requests (`view-keys`), so the same request reads the same everywhere.
