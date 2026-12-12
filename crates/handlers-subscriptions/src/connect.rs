use crate::Error;
use axum::{
    Extension, Json,
    extract::{Path, State, rejection::JsonRejection},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{self as subscriptions, SubscriptionError, Transport};
use bochi_ai_wire_subscriptions::{
    SubscriptionConnectCallbackData, SubscriptionConnectData, SubscriptionConnectImportData,
    SubscriptionConnectStartData, SubscriptionConnectStatusData, SubscriptionConnectedData,
};

fn body<T>(body: Result<Json<T>, JsonRejection>, message: &'static str) -> Result<T, Error> {
    body.map(|Json(b)| b)
        .map_err(|_| SubscriptionError::Invalid(message).into())
}

pub async fn start(
    State(store): State<RecordStore>,
    Extension(owner): Extension<String>,
    request: Result<Json<SubscriptionConnectStartData>, JsonRejection>,
) -> Result<Json<SubscriptionConnectData>, Error> {
    let request = body(request, "choose one subscription provider or kind")?;
    Ok(Json(
        subscriptions::start_connect(&store, &owner, &request).await?,
    ))
}

pub async fn status(
    State(store): State<RecordStore>,
    Extension(owner): Extension<String>,
    Path(state): Path<String>,
) -> Result<Json<SubscriptionConnectStatusData>, Error> {
    Ok(Json(
        subscriptions::connect_status(&store, &owner, &state).await?,
    ))
}

pub async fn callback(
    Extension(transport): Extension<Transport>,
    State(store): State<RecordStore>,
    Extension(owner): Extension<String>,
    Path(state): Path<String>,
    request: Result<Json<SubscriptionConnectCallbackData>, JsonRejection>,
) -> Result<Json<SubscriptionConnectedData>, Error> {
    let request = body(
        request,
        "Paste the address your browser ended on after signing in.",
    )?;
    Ok(Json(
        subscriptions::complete_connect(&store, &owner, &state, &request, &transport).await?,
    ))
}

pub async fn import(
    State(store): State<RecordStore>,
    request: Result<Json<SubscriptionConnectImportData>, JsonRejection>,
) -> Result<Json<SubscriptionConnectedData>, Error> {
    let request = body(request, "Upload a Claude or ChatGPT credential file.")?;
    Ok(Json(subscriptions::import_connect(&store, &request).await?))
}
