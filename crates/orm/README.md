# Gateway database entities

The `record` SeaORM entity maps each (collection, ID) pair to a JSON document, a revision for conditional writes and an incarnation that survives edits. Converting a record model into the wire `Record` drops the collection name, which the caller already supplied. The record store reserves the `@store/revision` row for the database-wide revision sequence.

[Database migrations](../migrations/README.md) create the records table. The [record store](../record-store/README.md) writes them and the [query crate](../queries/README.md) reads reports and directories.
