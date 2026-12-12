use crate::{
    Access, AccessError,
    team::{Team, User, sync_team_membership_in},
    validation::decode,
};
use bochi_ai_wire_session::{
    ConsoleRole, ConsoleSessionData, OidcIssuerConfigData, OidcMappingPreviewData,
    OidcMappingPreviewRequestData,
};
use std::collections::{BTreeMap, BTreeSet};
struct Effective {
    role: ConsoleRole,
    team_id: Option<String>,
    group: String,
    models: BTreeSet<String>,
}
async fn user(a: &Access, id: &str) -> Result<Option<User>, AccessError> {
    a.store
        .get("users", id)
        .await?
        .map(|v| decode(v.data))
        .transpose()
}
async fn resolve(
    a: &Access,
    cfg: &OidcIssuerConfigData,
    groups: &[String],
    user: Option<&User>,
) -> Result<Option<Effective>, AccessError> {
    if !cfg.enabled || user.is_some_and(|u| u.disabled) {
        return Ok(None);
    }
    let mut chosen: Option<Effective> = None;
    let mut teams: BTreeMap<String, Option<Team>> = BTreeMap::new();
    for grant in cfg.mappings.iter().filter(|m| groups.contains(&m.group)) {
        let (role, team_id) = match user.filter(|u| u.user_role != ConsoleRole::GatewayAdmin) {
            Some(u) => {
                if u.team_id.is_none() || grant.team_id.is_some() && grant.team_id != u.team_id {
                    continue;
                }
                (
                    grant.role.clone().min(u.user_role.clone()),
                    u.team_id.clone(),
                )
            }
            None => (grant.role.clone(), grant.team_id.clone()),
        };
        if chosen.as_ref().is_some_and(|p| p.role >= role) {
            continue;
        }
        let mut models = BTreeSet::new();
        if let Some(id) = team_id.as_ref() {
            if !teams.contains_key(id) {
                let value = a
                    .store
                    .get("teams", id)
                    .await?
                    .map(|r| decode(r.data))
                    .transpose()?;
                teams.insert(id.clone(), value);
            }
            let Some(t) = teams
                .get(id)
                .and_then(Option::as_ref)
                .filter(|t| !t.blocked)
            else {
                continue;
            };
            models.extend(t.models.iter().cloned());
        }
        chosen = Some(Effective {
            role,
            team_id,
            group: grant.group.clone(),
            models,
        });
    }
    Ok(chosen)
}
pub(crate) async fn grants(
    a: &Access,
    user_id: &str,
    groups: &[String],
    version: i64,
    verified_issuer: Option<&str>,
) -> Result<ConsoleSessionData, AccessError> {
    let (current, cfg) = a
        .issuer_settings(a.store.db())
        .await?
        .ok_or(AccessError::Unauthorized)?;
    if !cfg.enabled
        || current != version
        || verified_issuer.is_some_and(|issuer| issuer != cfg.issuer)
    {
        return Err(AccessError::Unauthorized);
    }
    let mut user = user(a, user_id).await?;
    if user.is_none() && verified_issuer.is_some() {
        let initial = resolve(a, &cfg, groups, None)
            .await?
            .ok_or(AccessError::Forbidden)?;
        let value = User {
            user_id: user_id.into(),
            team_id: initial.team_id,
            user_role: initial.role,
            disabled: false,
            user_email: None,
            user_alias: None,
        };
        let tx = a.store.begin_write().await?;
        if let Some(existing) = a.store.get_in(&tx, "users", user_id).await? {
            tx.commit().await?;
            user = Some(decode(existing.data)?);
        } else {
            a.store
                .put_in(&tx, "users", user_id, serde_json::json!(&value), None)
                .await?;
            if let Some(team_id) = value.team_id.as_deref() {
                sync_team_membership_in(
                    &a.store,
                    &tx,
                    user_id,
                    None,
                    Some(team_id),
                    &value.user_role,
                )
                .await?;
            }
            tx.commit().await?;
            user = Some(value);
        }
    }
    let user = user.ok_or(AccessError::Forbidden)?;
    let grant = resolve(a, &cfg, groups, Some(&user))
        .await?
        .ok_or(AccessError::Forbidden)?;
    Ok(ConsoleSessionData {
        user_id: user_id.into(),
        role: grant.role,
        team_id: grant.team_id,
        models: grant.models,
    })
}

impl Access {
    pub async fn preview_mapping(
        &self,
        claims: OidcMappingPreviewRequestData,
    ) -> Result<OidcMappingPreviewData, AccessError> {
        if claims.groups.len() > 512 {
            return Err(AccessError::Invalid("group count"));
        }
        for group in &claims.groups {
            crate::validation::label(group)?;
        }
        let (_, cfg) = self
            .issuer_settings(self.store.db())
            .await?
            .ok_or(AccessError::Missing)?;
        let member = if let Some(id) = claims.user_id.as_deref() {
            crate::validation::id(id)?;
            Some(user(self, id).await?.ok_or(AccessError::Missing)?)
        } else {
            None
        };
        let grant = resolve(self, &cfg, &claims.groups, member.as_ref()).await?;
        Ok(match grant {
            Some(g) => OidcMappingPreviewData {
                matched: true,
                role: Some(g.role),
                team_id: g.team_id,
                group: Some(g.group),
            },
            None => OidcMappingPreviewData {
                matched: false,
                role: None,
                team_id: None,
                group: None,
            },
        })
    }
}
