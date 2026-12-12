# Versioned record storage

Opens the gateway's SQLite database, runs its SeaORM migrations, and encrypts credential and response payloads with the configured 32-byte key. The database uses WAL mode and a bounded connection pool.

Records are addressed by collection and ID. A create passes no expected version. Updates and deletes require the version the caller read and return `StoreError::Conflict` on a mismatch. Each successful insert or update advances the database-wide revision. A record retains its incarnation across edits and receives a new one after deletion and recreation. A stale revision or credential binding therefore cannot apply to a replacement record.

`begin_write` takes SQLite's immediate writer lock before a caller reads grants or balances. The [spend ledger](../accounting/src/ledger.rs) uses that lock for its balance checks and reservation. The `*_in` methods let the caller check and update several records under that lock. Single-record `put` and `delete` open and commit their own transactions.

`seal` and `open` use XChaCha20-Poly1305 with a fresh nonce and caller-supplied associated data. Callers bind that context to the payload's purpose and owning records. Filtered reports, retention and pagination live in [the queries crate](../queries/README.md).

`seal_bytes` and `open_bytes` use the same envelope in a SQLite BLOB. The full request log store uses them for active and compressed bodies.
