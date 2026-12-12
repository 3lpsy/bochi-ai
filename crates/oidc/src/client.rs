use crate::{
    GroupClaim,
    discovery::{self, Metadata},
    transport::{self, Error},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_trace_context::Operation;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

#[derive(Clone)]
pub struct Provider {
    client: reqwest::Client,
    metadata: Metadata,
    client_id: String,
    redirect: String,
}
pub struct Identity {
    issuer: String,
    subject: String,
    groups: Vec<String>,
    email: Option<String>,
    name: Option<String>,
}
impl Identity {
    pub fn into_claims(self) -> (String, String, Vec<String>) {
        (self.issuer, self.subject, self.groups)
    }
    /// Display claims for directory pickers; never used for authorization.
    pub fn profile(&self) -> (Option<&str>, Option<&str>) {
        (self.email.as_deref(), self.name.as_deref())
    }
}
fn display_claim(info: &Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .filter_map(|name| info[*name].as_str())
        .map(str::trim)
        .find(|v| !v.is_empty() && v.len() <= 254 && !v.chars().any(char::is_control))
        .map(str::to_owned)
}
#[derive(Deserialize)]
struct Token {
    access_token: String,
    token_type: String,
}
impl Provider {
    pub async fn discover(
        issuer: &str,
        client_id: &str,
        redirect: &str,
        ca: Option<&str>,
    ) -> Result<Self, Error> {
        let client = transport::client(ca)?;
        let metadata = discovery::discover(&client, issuer).await?;
        Ok(Self {
            client,
            metadata,
            client_id: client_id.into(),
            redirect: redirect.into(),
        })
    }
    pub fn authorize(&self, state: &str, verifier: &str, scope: &str) -> Url {
        let mut url = self.metadata.authorize.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", scope)
            .append_pair("state", state)
            .append_pair("code_challenge_method", "S256")
            .append_pair(
                "code_challenge",
                &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
            );
        url
    }
    /// Identity comes from UserInfo using the access token from this code exchange.
    pub async fn identity(
        &self,
        code: &str,
        verifier: &str,
        secret: &str,
        groups_claim: GroupClaim<'_>,
    ) -> Result<Identity, Error> {
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.redirect.as_str()),
            ("code_verifier", verifier),
        ];
        let mut request = self.client.post(self.metadata.token.clone());
        if self.metadata.post_secret {
            fields.extend([
                ("client_id", self.client_id.as_str()),
                ("client_secret", secret),
            ]);
        } else {
            let form_encode =
                |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
            request = request.basic_auth(form_encode(&self.client_id), Some(form_encode(secret)));
        }
        let token: Token = transport::read(Operation::OidcToken, request.form(&fields)).await?;
        if !token.token_type.eq_ignore_ascii_case("bearer")
            || token.access_token.is_empty()
            || token.access_token.len() > 16384
        {
            return Err(Error);
        }
        let info: Value = transport::read(
            Operation::OidcUserInfo,
            self.client
                .get(self.metadata.userinfo.clone())
                .bearer_auth(token.access_token),
        )
        .await?;
        let subject = info["sub"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 255 && !s.chars().any(char::is_control))
            .ok_or(Error)?
            .to_owned();
        let groups = groups_claim.groups(&info)?;
        Ok(Identity {
            issuer: self.metadata.issuer.clone(),
            subject,
            groups,
            email: display_claim(&info, &["email"]),
            name: display_claim(&info, &["name", "preferred_username"]),
        })
    }
}
