# bochi-ai-handlers-directory

Authenticated administrator handlers for teams, users, budgets, memberships and the virtual-key directory. The route registry applies the administrator guard before dispatch. [Routes](../../routes/src/directory.rs)

The console lists one filtered page at a time. Each item carries its persisted revision. Native creates and updates return the saved record. Updates and archives check the revision inside the write transaction. A membership change checks both the team and user revisions before writing either row. [Native reads](src/native/rows.rs) · [Native writes](src/native/writes.rs) · [Membership](src/native/membership.rs)

The common management routes accept LiteLLM request bodies and preserve their response shapes and validation order. Both interfaces use the same reference checks, archive operation and membership transaction. A failed archive batch rolls back every row. [Upserts](src/lifecycle/upsert.rs) · [Archive batches](src/lifecycle/archive.rs) · [Membership transaction](src/lifecycle/membership.rs)
