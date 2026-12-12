use crate::Error;
use axum::{
    Json,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::StatusCode,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{SubscriptionError, provider_credentials, subscription_credentials};
use bochi_ai_wire_meta::{CredentialGenerationParams, CredentialStateData};
use bochi_ai_wire_providers::ProviderCredentialStoreData;
use bochi_ai_wire_subscriptions::SubscriptionCredentialStoreData;
use validator::Validate;

fn checked<T: Validate>(body: Result<Json<T>, JsonRejection>) -> Result<T, Error> {
    let Json(body) = body.map_err(|_| SubscriptionError::Invalid("invalid credential body"))?;
    body.validate()
        .map_err(|_| SubscriptionError::Invalid("invalid credential or generation"))?;
    Ok(body)
}

fn generation(params: CredentialGenerationParams) -> Result<String, Error> {
    params
        .validate()
        .map_err(|_| SubscriptionError::Invalid("invalid generation"))?;
    Ok(params.generation)
}

pub async fn provider(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<CredentialStateData>, Error> {
    Ok(Json(provider_credentials::get(&store, &id).await?))
}

pub async fn put_provider(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    body: Result<Json<ProviderCredentialStoreData>, JsonRejection>,
) -> Result<Json<CredentialStateData>, Error> {
    let body = checked(body)?;
    Ok(Json(
        provider_credentials::put(&store, &id, &body.generation, &body.token).await?,
    ))
}

pub async fn remove_provider(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Query(params): Query<CredentialGenerationParams>,
) -> Result<StatusCode, Error> {
    provider_credentials::remove(&store, &id, &generation(params)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn subscription(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
) -> Result<Json<CredentialStateData>, Error> {
    Ok(Json(subscription_credentials::get(&store, &id).await?))
}

pub async fn put_subscription(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    body: Result<Json<SubscriptionCredentialStoreData>, JsonRejection>,
) -> Result<Json<CredentialStateData>, Error> {
    let body = checked(body)?;
    Ok(Json(
        subscription_credentials::put(&store, &id, &body.generation, &body.credential).await?,
    ))
}

pub async fn remove_subscription(
    State(store): State<RecordStore>,
    Path(id): Path<String>,
    Query(params): Query<CredentialGenerationParams>,
) -> Result<StatusCode, Error> {
    subscription_credentials::remove(&store, &id, &generation(params)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
