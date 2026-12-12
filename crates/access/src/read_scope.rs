use crate::{Access, AccessError, KeyAccess, account::digest, auth, key_ops};
use axum::http::HeaderMap;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_session::ConsoleRole;

pub enum Scope {
    All,
    Key(KeyAccess),
    Team(String),
}
impl Scope {
    pub async fn read(a: &Access, h: &HeaderMap) -> Result<Self, AccessError> {
        if h.contains_key("authorization") {
            if auth::bootstrap_key(a, h).is_ok() {
                return Ok(Self::All);
            }
            return Ok(Self::Key(a.authorize_key(h, None).await?));
        }
        let person = auth::principal(a, h, false).await?;
        match person.role {
            ConsoleRole::GatewayAdmin => Ok(Self::All),
            ConsoleRole::TeamAdmin => Ok(Self::Team(person.team_id.ok_or(AccessError::Forbidden)?)),
            ConsoleRole::Member => Err(AccessError::Forbidden),
        }
    }
    pub fn team(&self, requested: Option<String>) -> Result<Option<String>, AccessError> {
        let bound = match self {
            Self::Team(team) => Some(team),
            Self::Key(key) => Some(&key.team_id),
            Self::All => None,
        };
        if let Some(team) = bound {
            if requested.as_ref().is_some_and(|v| v != team) {
                return Err(AccessError::Forbidden);
            }
            Ok(Some(team.clone()))
        } else {
            Ok(requested)
        }
    }
    pub async fn key(
        &self,
        a: &Access,
        requested: Option<&str>,
    ) -> Result<Option<RecordData>, AccessError> {
        if let Self::Key(principal) = self {
            if requested.is_some_and(|v| {
                v != principal.key_id
                    && v != principal.hash
                    && !(v.starts_with("sk-") && digest(v) == principal.hash)
            }) {
                return Err(AccessError::Forbidden);
            }
            return Ok(Some(
                a.store
                    .get("keys", &principal.key_id)
                    .await?
                    .ok_or(AccessError::Unauthorized)?,
            ));
        }
        let Some(id) = requested else { return Ok(None) };
        let row = key_ops::lookup(a, id).await?;
        if let Self::Team(team) = self
            && row.data["team_id"] != *team
        {
            return Err(AccessError::Forbidden);
        }
        Ok(Some(row))
    }
}
