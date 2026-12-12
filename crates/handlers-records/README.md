# bochi-ai-handlers-records

The management records API edits provider, subscription, pool, model, policy and settings documents. `records` validates the collection and its cross-record references, and enforces version checks on updates. List requests accept a case-insensitive literal search, limit and offset. Deletions reject live references and remove credentials belonging to that record incarnation.

Deleting the gateway settings document tightens capture retention to the defaults it falls back to. SQLite reads and bounded history queries live in the query crate.

The top-level [routes](../../routes/src/records.rs) bind each writable collection to its configuration type. [Catalog handlers](src/catalog.rs) check stored JSON against that type and retain omitted fields in historic rows.

[Model writes and deletes](src/models.rs) serve both the versioned catalog and the common model routes. The target names an existing provider or pool. A model's upstream ID is literal. Legacy deployment ownership records let either route release an unused managed provider and its credential when the model is deleted or moved to another target.
