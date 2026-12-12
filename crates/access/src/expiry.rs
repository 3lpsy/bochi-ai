use crate::AccessError;
use bochi_ai_queries::{Expiry, expire};
use bochi_ai_record_store::RecordStore;

pub async fn prune(store: &RecordStore) -> Result<(), AccessError> {
    let now = chrono::Utc::now().timestamp();
    for kind in [Expiry::Session, Expiry::PendingLogin] {
        expire(store.db(), kind, now).await?;
    }
    Ok(())
}
