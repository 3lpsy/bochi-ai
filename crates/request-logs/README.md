# Full request logs

The gateway calls `policy` at admission. Capture defaults to off. A model may opt out or shorten the gateway's archive and prune intervals. Tightening a policy also shortens existing deadlines. Each capture keeps its original prune deadline as an upper bound.

`save` reads each body in 256 KiB chunks. Each encrypted chunk binds its request ID, team, key, user, session, model, body direction, chunk number, generation and storage format using XChaCha20-Poly1305 associated data. The completed generation, byte counts and capture notes become visible together. A failed reader leaves no partial record. Maintenance removes abandoned staging generations after one day.

Archiving compresses each chunk with DEFLATE before encryption. Restore replaces the compressed generation and starts a new active interval, capped at the prune deadline. A generation swap checks the old generation and retention deadlines in the same transaction that removes the old chunks. Capture writers have their own worker permits.

`detail` returns the first page of both bodies. `body_page` reads one direction at a byte offset. Text pages end at a UTF-8 boundary and binary pages use base64. Archived bodies require restore before inspection.

`list` orders requests by admission time and breaks ties by database ID. A conversation filter requires the team, virtual key and session together. Search covers metadata, raw text and message fragments across stream events, including archived content. Each page checks up to 64 candidate requests and finishes its current candidate before applying its 32 MiB scan budget. Follow the cursor even when a search page is empty.

`stats` measures encrypted payload bytes. It includes expired records awaiting physical deletion and reports unpublished staging bytes separately. SQLite reuses freed pages. The counters exclude indexes, free pages and the WAL.
