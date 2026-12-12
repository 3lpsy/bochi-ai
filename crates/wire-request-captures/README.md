# Full request log API types

The administrator console and capture handlers share filters for caller, model, session, archive state, request ID and literal text. The console uses the opaque conversation ID on a capture summary to search within that conversation. The cursor carries the last examined capture time and tie-breaking ID.

An archived detail contains a summary. An active detail or restore returns the first request and response pages. Each `RequestCaptureBodyData` carries its encoding, absolute byte offset, total size, optional next offset, truncation flag and capture note. `CaptureBodySide` selects the request or response independently when loading more bytes.

Storage totals measure active and archived encrypted payloads. `staging_bytes` counts chunks waiting for their generation to publish or be cleaned up.
