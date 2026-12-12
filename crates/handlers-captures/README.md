# Request capture handlers

The gateway administrator routes use these handlers to browse captures, search request and response content, inspect storage usage and restore a compressed capture. Search accepts filters in a POST body to keep search text out of URLs.

A body page accepts a side (request or response) and byte offset. The response includes the next offset when more bytes are available. Reading or restoring an individual capture first writes the actor and request ID to the audit ledger. Those operations require the administrator middleware's audit context. The routing crate sets `Cache-Control: no-store` on the responses.
