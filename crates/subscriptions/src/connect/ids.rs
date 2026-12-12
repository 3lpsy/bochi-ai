use crate::{
    SubscriptionError,
    catalog::{Kind, Result},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::is_catalog_id;

/// `claude-ada-example-test` from the email, or a random suffix without one.
pub(super) fn account_id(kind: Kind, email: Option<&str>) -> String {
    let mut slug = String::new();
    for c in email.unwrap_or("").chars() {
        match c.to_ascii_lowercase() {
            c @ ('a'..='z' | '0'..='9') => slug.push(c),
            _ if !slug.ends_with('-') && !slug.is_empty() => slug.push('-'),
            _ => {}
        }
    }
    slug.truncate(64);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        let random = uuid::Uuid::new_v4().simple().to_string();
        return format!("{}-{}", kind.name(), &random[..8]);
    }
    format!("{}-{slug}", kind.name())
}

pub(super) async fn free_id(
    store: &RecordStore,
    tx: &sea_orm::DatabaseTransaction,
    base: &str,
) -> Result<String> {
    for n in 1..100 {
        let id = if n == 1 {
            base.to_owned()
        } else {
            format!("{base}-{n}")
        };
        if is_catalog_id(&id) && store.get_in(tx, "subscriptions", &id).await?.is_none() {
            return Ok(id);
        }
    }
    Err(SubscriptionError::Conflict)
}
