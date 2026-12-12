use bochi_ai_trace_context::{Operation, note_status, operation_result, traceparent};
use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use std::time::Duration;
use url::Url;

#[derive(thiserror::Error, Debug)]
#[error("identity provider request failed")]
pub struct Error;

pub(crate) fn https(value: &str) -> Result<Url, Error> {
    let url = Url::parse(value).map_err(|_| Error)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(Error);
    }
    Ok(url)
}
pub fn validate_ca(pem: &str) -> Result<(), Error> {
    certificate(pem).map(|_| ())
}
fn certificate(pem: &str) -> Result<reqwest::Certificate, Error> {
    if pem.len() > 65536 || !pem.starts_with("-----BEGIN CERTIFICATE-----") {
        return Err(Error);
    }
    reqwest::Certificate::from_pem(pem.as_bytes()).map_err(|_| Error)
}
pub(crate) fn client(ca: Option<&str>) -> Result<reqwest::Client, Error> {
    let mut builder = reqwest::Client::builder();
    if let Some(pem) = ca {
        builder = builder.add_root_certificate(certificate(pem)?);
    }
    builder
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| Error)
}
/// One call to the identity provider as the unit `operation`, which continues the trace there.
pub(crate) async fn read<T: DeserializeOwned>(
    operation: Operation,
    request: reqwest::RequestBuilder,
) -> Result<T, Error> {
    operation_result(operation, receive(request)).await
}

async fn receive<T: DeserializeOwned>(mut request: reqwest::RequestBuilder) -> Result<T, Error> {
    if let Some(parent) = traceparent() {
        request = request.header("traceparent", parent);
    }
    let response = request.send().await.map_err(|_| Error)?;
    note_status(response.status().as_u16());
    let response = response.error_for_status().map_err(|_| Error)?;
    let mut bytes = Vec::new();
    let mut body = response.bytes_stream();
    while let Some(part) = body.next().await {
        let part = part.map_err(|_| Error)?;
        if bytes.len() + part.len() > 128 * 1024 {
            return Err(Error);
        }
        bytes.extend_from_slice(&part)
    }
    serde_json::from_slice(&bytes).map_err(|_| Error)
}
