use bochi_ai_webui_client::{ApiError, get, segment, write_json};
use bochi_ai_wire_subscriptions::{
    SubscriptionConnectCallbackData, SubscriptionConnectData, SubscriptionConnectImportData,
    SubscriptionConnectStartData, SubscriptionConnectStatusData, SubscriptionConnectedData,
};

const PATH: &str = "/api/admin/subscriptions/connect";

/// Starts a subscription sign-in; completing it creates the account.
pub async fn start(
    input: &SubscriptionConnectStartData,
) -> Result<SubscriptionConnectData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}

/// Polled every few seconds while the operator signs in.
pub async fn status(state: &str) -> Result<SubscriptionConnectStatusData, ApiError> {
    get(&format!("{PATH}/{}", segment(state))).await
}

/// Sends what the operator pasted: the callback address the browser ended on.
pub async fn callback(state: &str, response: &str) -> Result<SubscriptionConnectedData, ApiError> {
    let body = SubscriptionConnectCallbackData {
        response: response.trim().to_owned(),
    };
    crate::invalid::ensure_valid(&body)?;
    write_json(
        "POST",
        &format!("{PATH}/{}/callback", segment(state)),
        &body,
    )
    .await
}

/// Creates an account from an uploaded credential file, or updates the one with its email.
pub async fn import(
    input: &SubscriptionConnectImportData,
) -> Result<SubscriptionConnectedData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", "/api/admin/subscriptions/import", input).await
}
