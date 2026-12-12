use crate::Error;
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{self as accounts, Transport};
use bochi_ai_wire_subscriptions::{
    SubscriptionQuotaData, SubscriptionRefreshData, SubscriptionStatusData,
};

pub async fn refresh(
    Extension(transport): Extension<Transport>,
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<SubscriptionRefreshData>, Error> {
    accounts::refresh_account(&store, &id, &transport).await?;
    Ok(Json(SubscriptionRefreshData::Refreshed))
}
pub async fn status(
    State(store): State<RecordStore>,
) -> Result<Json<Vec<SubscriptionStatusData>>, Error> {
    Ok(Json(accounts::account_status(&store).await?))
}
pub async fn probe_quota(
    Extension(transport): Extension<Transport>,
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<SubscriptionQuotaData>, Error> {
    Ok(Json(SubscriptionQuotaData {
        windows: accounts::probe_quota(&store, &id, &transport).await?,
    }))
}
