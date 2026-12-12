# bochi-ai-handlers-shared

Management handlers return `Error` when a configuration record is missing, a revision conflicts, or SQLite is unavailable. Its Axum response keeps the operator-visible HTTP status and the shared `error.message` envelope. Database messages stay inside the process.

[`StoredDocument<T>`](src/document.rs) checks a persisted document against its response schema and preserves the original fields when it is returned. A read of an older row can distinguish an omitted property from an explicit null.
