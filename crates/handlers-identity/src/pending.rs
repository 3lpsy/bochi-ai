use bochi_ai_access::{Access, AccessError};
use bochi_ai_queries::{Expiry, evict_oldest_expiring, expire};
use serde_json::Value;

const MAX_PENDING: u64 = 1024;

pub(crate) async fn save(a: &Access, id: &str, value: Value) -> Result<(), AccessError> {
    let tx = a.store().begin_write().await?;
    expire(&tx, Expiry::PendingLogin, chrono::Utc::now().timestamp()).await?;
    evict_oldest_expiring(&tx, Expiry::PendingLogin, MAX_PENDING - 1).await?;
    a.store()
        .put_in(&tx, "oidc_pending", id, value, None)
        .await?;
    tx.commit().await?;
    Ok(())
}
