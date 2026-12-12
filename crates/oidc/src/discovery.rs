use crate::transport::{self, Error};
use bochi_ai_trace_context::Operation;
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
struct Document {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
    #[serde(default)]
    token_endpoint_auth_methods_supported: Vec<String>,
}
#[derive(Clone)]
pub(crate) struct Metadata {
    pub issuer: String,
    pub authorize: Url,
    pub token: Url,
    pub userinfo: Url,
    pub post_secret: bool,
}
pub(crate) async fn discover(client: &reqwest::Client, issuer: &str) -> Result<Metadata, Error> {
    let url = transport::https(issuer)?;
    if url.query().is_some() {
        return Err(Error);
    }
    let url = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let doc: Document = transport::read(Operation::OidcDiscovery, client.get(url)).await?;
    if doc.issuer != issuer {
        return Err(Error);
    }
    let methods = &doc.token_endpoint_auth_methods_supported;
    let post_secret = !methods.is_empty() && !methods.iter().any(|m| m == "client_secret_basic");
    if post_secret && !methods.iter().any(|m| m == "client_secret_post") {
        return Err(Error);
    }
    Ok(Metadata {
        issuer: doc.issuer,
        authorize: transport::https(&doc.authorization_endpoint)?,
        token: transport::https(&doc.token_endpoint)?,
        userinfo: transport::https(&doc.userinfo_endpoint)?,
        post_secret,
    })
}
