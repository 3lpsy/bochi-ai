use crate::SubscriptionError;
use crate::catalog::Result;
use bochi_ai_trace_context::{note_peer, note_status};
use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder};
use serde_json::Value;
use std::{sync::OnceLock, time::Duration};

static CLIENT: OnceLock<Client> = OnceLock::new();

#[derive(Clone, Default)]
pub struct Transport {
    pub compatible: Option<Client>,
    pub subscription: Option<Client>,
}
impl Transport {
    pub(crate) fn subscription(&self) -> Result<&Client> {
        match &self.subscription {
            Some(c) => Ok(c),
            None => client(),
        }
    }
    pub(crate) fn compatible(&self) -> Result<&Client> {
        match &self.compatible {
            Some(c) => Ok(c),
            None => client(),
        }
    }
}
pub fn builder() -> reqwest::ClientBuilder {
    Client::builder()
        .no_proxy()
        .https_only(true)
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
}
pub(crate) fn client() -> Result<&'static Client> {
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    let c = builder().build().map_err(|_| SubscriptionError::Upstream)?;
    Ok(CLIENT.get_or_init(|| c))
}
pub(crate) fn status_error(status: u16, forbidden_is_unauthorized: bool) -> SubscriptionError {
    match status {
        400 | 401 => SubscriptionError::Unauthorized,
        403 if forbidden_is_unauthorized => SubscriptionError::Unauthorized,
        _ => SubscriptionError::Upstream,
    }
}
pub(crate) async fn json(req: RequestBuilder) -> Result<Value> {
    json_within(req, 256 * 1024).await
}
/// OAuth token endpoints can return transient 403s from edge WAFs; retry those as upstream errors.
pub(crate) async fn oauth_json(req: RequestBuilder) -> Result<Value> {
    json_within_mode(req, 256 * 1024, false).await
}
/// Model listings from aggregators run to megabytes, so their reads take a larger cap.
pub(crate) async fn json_within(req: RequestBuilder, limit: usize) -> Result<Value> {
    json_within_mode(req, limit, true).await
}
async fn json_within_mode(
    req: RequestBuilder,
    limit: usize,
    forbidden_is_unauthorized: bool,
) -> Result<Value> {
    let (client, request) = req.build_split();
    let request = request.map_err(|_| SubscriptionError::Upstream)?;
    // The host only: these URLs can carry an account or a token in their path or query.
    if let Some(host) = request.url().host_str() {
        match request.url().port() {
            Some(port) => note_peer(&format!("{host}:{port}"), None),
            None => note_peer(host, None),
        }
    }
    let response = client
        .execute(request)
        .await
        .map_err(|_| SubscriptionError::Upstream)?;
    note_status(response.status().as_u16());
    if !response.status().is_success() {
        return Err(status_error(
            response.status().as_u16(),
            forbidden_is_unauthorized,
        ));
    }
    let mut bytes = vec![];
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let data = chunk.map_err(|_| SubscriptionError::Upstream)?;
        if bytes.len() + data.len() > limit {
            return Err(SubscriptionError::Upstream);
        }
        bytes.extend_from_slice(&data);
    }
    serde_json::from_slice(&bytes).map_err(|_| SubscriptionError::Upstream)
}
