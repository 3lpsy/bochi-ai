use crate::remove::{erase, is_referenced};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use sea_orm::DatabaseTransaction;

async fn release_provider(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    binding: &RecordData,
) -> Result<(), Error> {
    let Some(id) = binding.data["provider"].as_str() else {
        return Ok(());
    };
    if let Some(provider) = store.get_in(tx, "providers", id).await?
        && binding.data["provider_incarnation"] == provider.incarnation
        && !is_referenced(store, tx, "providers", id).await?
    {
        erase(store, tx, "providers", &provider).await?;
    }
    Ok(())
}

async fn remove_binding(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    binding: &RecordData,
) -> Result<(), Error> {
    release_provider(store, tx, binding).await?;
    store
        .delete_in(tx, "deployment_ids", &binding.id, binding.version)
        .await?;
    Ok(())
}

/// A stale binding may only release the provider incarnation it owns.
pub async fn reclaim_stale_deployment_ids(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    id: &str,
) -> Result<bool, Error> {
    let mut removed = false;
    for binding in bochi_ai_queries::deployment_bindings(tx, id)
        .await
        .map_err(|_| Error::database())?
    {
        let alias = binding.data["alias"].as_str().ok_or_else(Error::database)?;
        let incarnation = binding.data["incarnation"]
            .as_str()
            .ok_or_else(Error::database)?;
        if store
            .get_in(tx, "models", alias)
            .await?
            .is_none_or(|model| model.incarnation != incarnation)
        {
            remove_binding(store, tx, &binding).await?;
            removed = true;
        }
    }
    Ok(removed)
}

pub(super) async fn release_detached_providers(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    model: &RecordData,
    target: &str,
) -> Result<(), Error> {
    for mut binding in bochi_ai_queries::deployment_bindings(tx, &model.id)
        .await
        .map_err(|_| Error::database())?
    {
        if binding.data["alias"] != model.id || binding.data["incarnation"] != model.incarnation {
            continue;
        }
        let Some(provider) = binding.data["provider"].as_str() else {
            continue;
        };
        if target.strip_prefix("provider:") == Some(provider) {
            continue;
        }
        release_provider(store, tx, &binding).await?;
        let fields = binding.data.as_object_mut().ok_or_else(Error::database)?;
        fields.remove("provider");
        fields.remove("provider_incarnation");
        store
            .put_in(
                tx,
                "deployment_ids",
                &binding.id,
                binding.data,
                Some(binding.version),
            )
            .await?;
    }
    Ok(())
}
