use bochi_ai_apiclient::{ApiClientError, ApiResponse, ApiStream, Method};
use bochi_ai_webui_provider_api::current_client;
use bochi_ai_wire_meta::{RequestableData, RequestableParams, ResponsableData};
use serde::Serialize;

pub async fn get<T: ResponsableData>(path: &str) -> Result<T, ApiClientError> {
    current_client().get(path).await
}

pub async fn get_with_params<T: ResponsableData>(
    path: &str,
    params: &impl RequestableParams,
) -> Result<T, ApiClientError> {
    current_client().get_with_params(path, params).await
}

pub async fn post<T: ResponsableData>(path: &str) -> Result<T, ApiClientError> {
    current_client().post(path).await
}

pub async fn write_json<B: RequestableData, T: ResponsableData>(
    method: &str,
    path: &str,
    body: &B,
) -> Result<T, ApiClientError> {
    let method = Method::from_name(method).ok_or(ApiClientError::Invalid)?;
    current_client().write_json(method, path, body).await
}

pub async fn delete_json_with_params<T: ResponsableData>(
    path: &str,
    params: &impl RequestableParams,
) -> Result<T, ApiClientError> {
    current_client().delete_json_with_params(path, params).await
}

pub async fn delete_with_params(
    path: &str,
    params: &impl RequestableParams,
) -> Result<(), ApiClientError> {
    current_client().delete_with_params(path, params).await
}

pub async fn post_empty(path: &str) -> Result<(), ApiClientError> {
    current_client().post_empty(path).await
}

pub async fn post_bearer(path: &str, token: &str) -> Result<(), ApiClientError> {
    current_client().post_bearer(path, token).await
}

pub async fn send_with<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: Option<&B>,
    token: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<ApiResponse, ApiClientError> {
    current_client()
        .send_raw(method, path, body, token, headers)
        .await
}

pub async fn send_stream<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: Option<&B>,
    token: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<ApiStream, ApiClientError> {
    current_client()
        .send_stream(method, path, body, token, headers)
        .await
}
