use crate::Error;
use bochi_ai_queries::{Expiry, expire};
use bochi_ai_record_store::RecordStore;
pub async fn prune(store: &RecordStore) -> Result<(), Error> {
    expire(store.db(), Expiry::Response, chrono::Utc::now().timestamp()).await?;
    Ok(())
}
