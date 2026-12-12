use crate::{AccessError, team::Team, validation::decode};
use axum::http::{HeaderMap, header::AUTHORIZATION};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bochi_ai_accounting::Ledger;
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, note_actor, note_team, operation_result};
use bochi_ai_wire_keys::VirtualKeyData;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use url::Url;

#[derive(Clone)]
pub struct Access {
    pub(crate) store: RecordStore,
    pub(crate) bootstrap: Arc<[u8; 32]>,
    pub(crate) origin: Arc<str>,
    pub(crate) ledger: Ledger,
}
#[derive(Clone, Debug)]
pub struct KeyAccess {
    pub key_id: String,
    pub team_id: String,
    pub user_id: Option<String>,
    pub allowed_models: Vec<String>,
    pub(crate) hash: String,
}
pub fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}
pub fn secret() -> Result<String, AccessError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| AccessError::Storage)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
pub(crate) fn bearer(headers: &HeaderMap) -> Result<&str, AccessError> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let text = values
        .next()
        .and_then(|v| v.to_str().ok())
        .ok_or(AccessError::Unauthorized)?;
    let (kind, credential) = text.split_once(' ').ok_or(AccessError::Unauthorized)?;
    if values.next().is_some()
        || !kind.eq_ignore_ascii_case("Bearer")
        || credential.is_empty()
        || credential.len() > 512
    {
        return Err(AccessError::Unauthorized);
    }
    Ok(credential)
}
// Lets handlers that need only the store share a router with ones that need `Access`.
impl axum::extract::FromRef<Access> for RecordStore {
    fn from_ref(access: &Access) -> Self {
        access.store.clone()
    }
}
impl Access {
    pub fn origin(&self) -> &str {
        &self.origin
    }
    pub fn store(&self) -> &RecordStore {
        &self.store
    }
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn new(
        store: RecordStore,
        bootstrap_token: &str,
        public_origin: &str,
    ) -> Result<Self, AccessError> {
        let origin =
            Url::parse(public_origin).map_err(|_| AccessError::Invalid("public origin"))?;
        if !matches!(origin.scheme(), "http" | "https")
            || origin.host_str().is_none()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || bootstrap_token.len() < 32
        {
            return Err(AccessError::Invalid("console configuration"));
        }
        Ok(Self {
            ledger: Ledger::new(store.clone()),
            store,
            bootstrap: Arc::new(Sha256::digest(bootstrap_token.as_bytes()).into()),
            origin: origin.origin().ascii_serialization().into(),
        })
    }
    pub(crate) async fn ensure_owner<C: sea_orm::ConnectionTrait>(
        &self,
        db: &C,
        key: &VirtualKeyData,
    ) -> Result<(), AccessError> {
        if let Some(id) = &key.user_id {
            let user = self
                .store
                .get_in(db, "users", id)
                .await?
                .ok_or(AccessError::Forbidden)?;
            let owner: crate::team::User = decode(user.data)?;
            if owner.disabled
                || (owner.user_role != bochi_ai_wire_session::ConsoleRole::GatewayAdmin
                    && owner.team_id.as_deref() != Some(&key.team_id))
            {
                return Err(AccessError::Forbidden);
            }
        }
        Ok(())
    }
    /// The virtual key a request presents, with its grants. Names its team and owner on the
    /// request's span; the key itself never rides on one.
    pub async fn authorize_key(
        &self,
        headers: &HeaderMap,
        model: Option<&str>,
    ) -> Result<KeyAccess, AccessError> {
        let key = operation_result(Operation::AuthKey, self.check_key(headers, model)).await?;
        note_team(&key.team_id);
        if let Some(user_id) = &key.user_id {
            note_actor(user_id);
        }
        Ok(key)
    }
    async fn check_key(
        &self,
        headers: &HeaderMap,
        model: Option<&str>,
    ) -> Result<KeyAccess, AccessError> {
        let token = bearer(headers)?;
        if !token.starts_with("sk-") {
            return Err(AccessError::Unauthorized);
        }
        let hash = digest(token);
        let lookup = self
            .store
            .get("key_hash", &hash)
            .await?
            .ok_or(AccessError::Unauthorized)?;
        let id = lookup.data.as_str().ok_or(AccessError::Storage)?;
        let key: VirtualKeyData = decode(
            self.store
                .get("keys", id)
                .await?
                .ok_or(AccessError::Unauthorized)?
                .data,
        )?;
        let team: Team = decode(
            self.store
                .get("teams", &key.team_id)
                .await?
                .ok_or(AccessError::Forbidden)?
                .data,
        )?;
        self.ensure_owner(self.store.db(), &key).await?;
        let grants = crate::key::grants(&key, &team)?;
        if model.is_some_and(|m| !bochi_ai_guards::is_model_allowed(&grants, m)) {
            return Err(AccessError::Forbidden);
        }
        Ok(KeyAccess {
            key_id: id.into(),
            team_id: key.team_id,
            user_id: key.user_id,
            allowed_models: grants,
            hash,
        })
    }
    pub async fn key_for_operator(&self, id: &str, model: &str) -> Result<KeyAccess, AccessError> {
        let key: VirtualKeyData = decode(
            self.store
                .get("keys", id)
                .await?
                .ok_or(AccessError::Missing)?
                .data,
        )?;
        let team: Team = decode(
            self.store
                .get("teams", &key.team_id)
                .await?
                .ok_or(AccessError::Forbidden)?
                .data,
        )?;
        self.ensure_owner(self.store.db(), &key).await?;
        let allowed_models = crate::key::grants(&key, &team)?;
        if !bochi_ai_guards::is_model_allowed(&allowed_models, model) {
            return Err(AccessError::Forbidden);
        }
        let binding = self
            .store
            .get("key_binding", id)
            .await?
            .ok_or(AccessError::Unauthorized)?;
        let hash = binding
            .data
            .as_str()
            .ok_or(AccessError::Storage)?
            .to_owned();
        Ok(KeyAccess {
            key_id: id.into(),
            team_id: key.team_id,
            user_id: key.user_id,
            allowed_models,
            hash,
        })
    }
}
