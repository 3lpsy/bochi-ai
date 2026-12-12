use bochi_ai_record_store::RecordStore;
pub async fn database() -> (tempfile::TempDir, RecordStore) {
    let dir = tempfile::tempdir().unwrap();
    let db = RecordStore::connect(&dir.path().join("queries.sqlite"), &[8; 32])
        .await
        .unwrap();
    (dir, db)
}
