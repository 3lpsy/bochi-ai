use bochi_ai_webui_client::{ApiError, get_with_params, post, segment, write_json};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_subscriptions::{
    SubscriptionAccountData, SubscriptionAccountSavedData, SubscriptionAccountStoreData,
    SubscriptionAccountUpdateData, SubscriptionQuotaData, SubscriptionRefreshData,
    SubscriptionStatusData,
};

const PATH: &str = "/api/admin/records/subscriptions";

pub async fn list(params: &RecordListParams) -> Result<Vec<SubscriptionAccountData>, ApiError> {
    get_with_params(PATH, params).await
}
pub async fn choices() -> Result<Vec<SubscriptionAccountData>, ApiError> {
    crate::records::choices(PATH).await
}
pub async fn create(
    input: &SubscriptionAccountStoreData,
) -> Result<SubscriptionAccountData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
/// Saves an edit; a changed plan comes back with the pools the account left and joined.
pub async fn update(
    id: &str,
    input: &SubscriptionAccountUpdateData,
) -> Result<SubscriptionAccountSavedData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &format!("{PATH}/{}", segment(id)), input).await
}

const ACCOUNTS: &str = "/api/admin/subscriptions";

pub async fn status() -> Result<Vec<SubscriptionStatusData>, ApiError> {
    bochi_ai_webui_client::get(&format!("{ACCOUNTS}/status")).await
}

pub async fn check_quota(id: &str) -> Result<SubscriptionQuotaData, ApiError> {
    post(&format!("{ACCOUNTS}/{}/quota", segment(id))).await
}

pub async fn refresh(id: &str) -> Result<SubscriptionRefreshData, ApiError> {
    post(&format!("{ACCOUNTS}/{}/refresh", segment(id))).await
}

pub async fn get(id: &str) -> Result<SubscriptionAccountData, ApiError> {
    bochi_ai_webui_client::get(&format!("{PATH}/{}", segment(id))).await
}

pub async fn remove(id: &str, version: i64) -> Result<(), ApiError> {
    bochi_ai_webui_client::delete_with_params(
        &format!("{PATH}/{}", segment(id)),
        &bochi_ai_wire_meta::RecordDeleteParams { version },
    )
    .await
}
