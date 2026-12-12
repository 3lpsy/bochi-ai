use axum::http::StatusCode;
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_policy::GatewaySettingsConfigData;

/// Deletes a record; deleting the gateway settings also tightens capture retention to the
/// defaults they fall back to.
pub(crate) async fn remove(
    s: &RecordStore,
    kind: &str,
    id: &str,
    version: i64,
) -> Result<(), Error> {
    if kind != "settings" {
        return crate::remove::record(s, kind, id, version).await;
    }
    let tx = s.begin_write().await?;
    let row = s.get_in(&tx, kind, id).await?.ok_or_else(Error::missing)?;
    if row.version != version {
        return Err(Error::new(
            StatusCode::CONFLICT,
            "record changed; refresh and try again",
        ));
    }
    s.delete_in(&tx, kind, id, version).await?;
    tx.commit().await.map_err(|_| Error::database())?;
    let defaults = GatewaySettingsConfigData::default();
    bochi_ai_request_logs::tighten(
        s,
        None,
        defaults.full_request_archive_days,
        defaults.full_request_prune_days,
    )
    .await?;
    Ok(())
}
