use crate::{
    Access, AccessError,
    account::{digest, secret},
    auth,
    validation::decode,
};
use axum::http::HeaderMap;
use bochi_ai_wire_session::ConsoleSessionData;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const SESSION_COOKIE: &str = "__Host-bochi-session";
const BOOTSTRAP_PREFIX: &str = "bootstrap.";

fn lookup_key(access: &Access, token: &str) -> String {
    if token.starts_with(BOOTSTRAP_PREFIX) {
        let hash = Sha256::new()
            .chain_update(b"bochi/bootstrap-session/v1")
            .chain_update(access.bootstrap.as_slice())
            .chain_update(token.as_bytes());
        hex::encode(hash.finalize())
    } else {
        digest(token)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Session {
    pub user_id: String,
    pub groups: Vec<String>,
    pub provider_version: i64,
    pub expires: i64,
    pub bootstrap: bool,
}
pub struct SessionToken {
    pub value: String,
    pub max_age: u64,
}
async fn issue(
    a: &Access,
    user_id: String,
    groups: Vec<String>,
    version: i64,
    bootstrap: bool,
) -> Result<SessionToken, AccessError> {
    let seconds = if bootstrap { 900 } else { 8 * 3600 };
    let nonce = secret()?;
    let token = if bootstrap {
        format!("{BOOTSTRAP_PREFIX}{nonce}")
    } else {
        nonce
    };
    let row = Session {
        user_id,
        groups,
        provider_version: version,
        expires: Utc::now().timestamp() + seconds as i64,
        bootstrap,
    };
    a.store
        .put(
            "sessions",
            &lookup_key(a, &token),
            serde_json::json!(row),
            None,
        )
        .await?;
    Ok(SessionToken {
        value: token,
        max_age: seconds,
    })
}
pub(crate) async fn load_session(a: &Access, h: &HeaderMap) -> Result<Session, AccessError> {
    let token = auth::cookie(h, SESSION_COOKIE).ok_or(AccessError::Unauthorized)?;
    let row = a
        .store
        .get("sessions", &lookup_key(a, token))
        .await?
        .ok_or(AccessError::Unauthorized)?;
    let session: Session = decode(row.data)?;
    if session.bootstrap != token.starts_with(BOOTSTRAP_PREFIX)
        || session.expires <= Utc::now().timestamp()
    {
        return Err(AccessError::Unauthorized);
    }
    Ok(session)
}

impl Access {
    pub async fn bootstrap_session(
        &self,
        headers: &HeaderMap,
    ) -> Result<(ConsoleSessionData, SessionToken), AccessError> {
        auth::owns_request(self, headers)?;
        auth::bootstrap_key(self, headers)?;
        let person = auth::operator();
        let token = issue(self, person.user_id.clone(), vec![], 0, true).await?;
        Ok((person, token))
    }
    pub async fn oidc_session(
        &self,
        identity: bochi_ai_oidc::Identity,
        expected_version: i64,
    ) -> Result<SessionToken, AccessError> {
        let (email, name) = identity.profile();
        let (email, name) = (email.map(str::to_owned), name.map(str::to_owned));
        let (issuer, subject, groups) = identity.into_claims();
        let id = format!("oidc-{}", digest(&format!("{issuer}\n{subject}")));
        crate::mapping::grants(self, &id, &groups, expected_version, Some(&issuer)).await?;
        crate::profile::record(self, &id, email, name).await?;
        issue(self, id, groups, expected_version, false).await
    }
    pub async fn revoke_session(&self, headers: &HeaderMap) -> Result<(), AccessError> {
        auth::owns_request(self, headers)?;
        if let Some(token) = auth::cookie(headers, SESSION_COOKIE) {
            let hash = lookup_key(self, token);
            if let Some(row) = self.store.get("sessions", &hash).await? {
                self.store.delete("sessions", &hash, row.version).await?;
            }
        }
        Ok(())
    }
}
