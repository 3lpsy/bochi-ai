use super::connect::{self, Peer};
use crate::{Gateway, error::Failure, limits::Permit, models};
use axum::http::{HeaderMap, StatusCode};
use bochi_ai_access::{AccessError, KeyAccess};
use bochi_ai_subscriptions::{Destination, ensure_pinned, resolve};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_policy::TeamPolicyConfigData;

pub(super) struct Session {
    pub gateway: Gateway,
    pub(super) auth: HeaderMap,
    pub(super) key: KeyAccess,
    pub(super) model: ModelDeploymentConfigData,
    version: i64,
    pub dst: Destination,
    pub alias: String,
    pub realtime: bool,
    pub(super) session_id: Option<String>,
    pub(super) client: Option<String>,
    pub path: &'static str,
    _permit: Permit,
}
impl Session {
    pub async fn open(
        g: Gateway,
        auth: HeaderMap,
        alias: String,
        realtime: bool,
        affinity: Option<&str>,
        permit: Permit,
    ) -> Result<(Self, Peer), Failure> {
        let key = g.access.authorize_key(&auth, Some(&alias)).await?;
        let row = g
            .store
            .get("models", &alias)
            .await?
            .ok_or(Failure::invalid("unknown model"))?;
        let model: ModelDeploymentConfigData =
            serde_json::from_value(row.data).map_err(|_| Failure::invalid("invalid model"))?;
        if !model.enabled
            || model
                .resource_team
                .as_ref()
                .is_some_and(|t| t != &key.team_id)
        {
            return Err(AccessError::Forbidden.into());
        }
        let dst = resolve(&g.store, &model.target, &model.upstream_model, affinity)
            .await
            .map_err(|_| Failure::upstream())?;
        let path = if realtime {
            "/v1/realtime"
        } else {
            "/v1/responses"
        };
        let session_id = bochi_ai_extractors::session_id(&auth)
            .or_else(|| Some(format!("ws_{}", uuid::Uuid::new_v4().simple())));
        let client = bochi_ai_extractors::client_name(&auth);
        let mut s = Self {
            gateway: g,
            session_id,
            client,
            auth,
            key,
            model,
            version: row.version,
            dst,
            realtime,
            alias,
            path,
            _permit: permit,
        };
        let (_, policy) = s.authorize().await?;
        for attempt in 0..=policy.retries {
            match connect::open(&s.gateway, &s.dst, path).await {
                Ok(peer) => return Ok((s, peer)),
                Err(_) if attempt < policy.retries && s.dst.provider_kind == "codex" => {
                    let next = resolve(
                        &s.gateway.store,
                        &s.model.target,
                        &s.model.upstream_model,
                        affinity,
                    )
                    .await
                    .map_err(|_| Failure::upstream())?;
                    if next.account == s.dst.account {
                        return Err(Failure::upstream());
                    }
                    s.dst = next;
                    s.authorize().await?;
                }
                Err(e) => return Err(e),
            }
        }
        Err(Failure::upstream())
    }
    pub async fn authorize(&self) -> Result<(KeyAccess, TeamPolicyConfigData), Failure> {
        let g = &self.gateway;
        let key = g
            .access
            .authorize_key(&self.auth, Some(&self.alias))
            .await?;
        let active = g
            .store
            .get("models", &self.alias)
            .await?
            .is_some_and(|r| r.version == self.version);
        if key.team_id != self.key.team_id
            || !active
            || matches!(self.dst.provider_kind.as_str(), "claude" | "antigravity")
            || self.realtime
                && (self.model.resource_team.as_ref() != Some(&key.team_id)
                    || self.dst.provider_kind != "compatible")
        {
            return Err(AccessError::Forbidden.into());
        }
        g.ensure_destination_access(&self.dst, &self.model, &key.team_id)
            .await?;
        ensure_pinned(
            &g.store,
            &self.model.target,
            &self.model.upstream_model,
            &self.dst,
        )
        .await
        .map_err(|_| {
            Failure::Reject(
                StatusCode::SERVICE_UNAVAILABLE,
                "pinned provider changed or is unavailable; reconnect",
            )
        })?;
        let policy = models::policy(g, &key).await?;
        if self.dst.metered
            && ((!policy.allow_hosted && self.dst.is_metered_fallback())
                || self.model.request_micros == 0
                    && self.model.input_micros_per_million == 0
                    && self.model.output_micros_per_million == 0)
        {
            return Err(AccessError::Forbidden.into());
        }
        Ok((key, policy))
    }
}
