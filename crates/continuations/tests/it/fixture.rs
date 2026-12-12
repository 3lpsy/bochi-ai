use bochi_ai_continuations::{self as history, Capture};
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
pub struct App {
    pub store: RecordStore,
    _directory: tempfile::TempDir,
}
impl App {
    pub async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&directory.path().join("history.db"), &[9; 32])
            .await
            .unwrap();
        for (kind, id) in [
            ("teams", "red"),
            ("teams", "blue"),
            ("keys", "k1"),
            ("keys", "k2"),
            ("models", "alpha"),
            ("models", "beta"),
        ] {
            store.put(kind, id, json!({}), None).await.unwrap();
        }
        Self {
            store,
            _directory: directory,
        }
    }
    pub async fn capture(&self, input: Value) -> Capture {
        history::prepare(
            &self.store,
            "red",
            "k1",
            "alpha",
            &mut json!({"store":true,"input":input}),
            false,
            &mut None,
        )
        .await
        .unwrap()
        .unwrap()
    }
}
