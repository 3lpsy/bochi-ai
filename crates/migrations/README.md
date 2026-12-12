# SQLite migrations

[RecordStore::connect](../record-store/src/connection.rs) runs the ordered [Migrator](src/migrator.rs) before the server accepts requests. The [records migration](src/m20261204_000001_records.rs) creates the composite collection and ID primary key, incarnation, revision and JSON data columns.

The [record entity](../orm/src/record.rs) maps the resulting table for both versioned writes and reporting queries.

The request captures migration adds encrypted payload storage and indexes for maintenance deadlines, models, users and scoped conversations. Receipt and usage rows retain their existing schema.

The conversation ID migration groups retained turns by team, virtual key ID, and session ID. It backfills capture metadata in batches and indexes the resulting ID and timestamp. Payload chunks remain encrypted throughout the migration. The migration carries its own copy of the ID hash and its own column names, so later changes to the live code cannot alter what it writes.
