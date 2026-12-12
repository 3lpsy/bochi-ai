use axum::{Json, extract::State};
use bochi_ai_access::{Access, AccessError, validate_id, validate_label};
use bochi_ai_wire_session::{
    ConsoleRole, OidcIssuerConfigData, OidcIssuerConfigUpdateData, OidcMappingPreviewData,
    OidcMappingPreviewRequestData,
};

fn validate(cfg: &OidcIssuerConfigData) -> Result<(), AccessError> {
    let addr = url::Url::parse(&cfg.issuer).map_err(|_| AccessError::Invalid("issuer"))?;
    if addr.scheme() != "https"
        || addr.query().is_some()
        || addr.fragment().is_some()
        || addr.host_str().is_none()
        || !addr.username().is_empty()
        || addr.password().is_some()
    {
        return Err(AccessError::Invalid("issuer"));
    }
    if let Some(ca) = &cfg.ca_pem {
        bochi_ai_oidc::validate_ca(ca).map_err(|_| AccessError::Invalid("OIDC CA certificate"))?;
    }
    validate_label(&cfg.client_id)?;
    if cfg.display_name.as_deref().is_some_and(|name| {
        !(1..=40).contains(&name.chars().count())
            || name.trim() != name
            || name.chars().any(char::is_control)
    }) {
        return Err(AccessError::Invalid("display name"));
    }
    bochi_ai_oidc::GroupClaim::new(&cfg.groups_claim, cfg.zitadel_organization_id.as_deref())
        .map_err(|_| AccessError::Invalid("groups claim or trusted Zitadel organization ID"))?;
    if cfg.mappings.len() > 512
        || cfg.scopes.len() > 512
        || !cfg.scopes.split_ascii_whitespace().any(|s| s == "openid")
    {
        return Err(AccessError::Invalid("OIDC configuration"));
    }
    for m in &cfg.mappings {
        validate_label(&m.group)?;
        match (&m.role, &m.team_id) {
            (ConsoleRole::GatewayAdmin, None) => {}
            (ConsoleRole::Member | ConsoleRole::TeamAdmin, Some(id)) => validate_id(id)?,
            _ => return Err(AccessError::Invalid("mapped team")),
        }
    }
    Ok(())
}

pub async fn get(State(a): State<Access>) -> Result<Json<OidcIssuerConfigData>, AccessError> {
    Ok(Json(
        a.issuer_settings(a.store().db())
            .await?
            .map(|(_, cfg)| cfg)
            .unwrap_or_default(),
    ))
}
pub async fn mapping_preview(
    State(a): State<Access>,
    Json(input): Json<OidcMappingPreviewRequestData>,
) -> Result<Json<OidcMappingPreviewData>, AccessError> {
    Ok(Json(a.preview_mapping(input).await?))
}
pub async fn update(
    State(a): State<Access>,
    Json(input): Json<OidcIssuerConfigUpdateData>,
) -> Result<Json<OidcIssuerConfigData>, AccessError> {
    Ok(Json(save(&a, input, None).await?.config))
}

pub(super) async fn save(
    a: &Access,
    input: OidcIssuerConfigUpdateData,
    expected: Option<i64>,
) -> Result<bochi_ai_wire_session::OidcIssuerStateData, AccessError> {
    validate(&input.config)?;
    let tx = a.store().begin_write().await?;
    let old = a.store().get_in(&tx, "oidc", "default").await?;
    if expected.is_some_and(|version| version != old.as_ref().map_or(0, |row| row.version)) {
        return Err(AccessError::Conflict);
    }
    let existing = a.store().get_in(&tx, "identity_secret", "default").await?;
    let changed = old.as_ref().is_none_or(|r| {
        r.data["issuer"] != input.config.issuer || r.data["client_id"] != input.config.client_id
    });
    if let Some(secret) = input.client_secret.filter(|s| !s.is_empty()) {
        if secret.len() > 16384 {
            return Err(AccessError::Invalid("client secret"));
        }
        let enc = a.store().seal("console-oidc", secret.as_bytes())?;
        a.store()
            .put_in(
                &tx,
                "identity_secret",
                "default",
                serde_json::json!(enc),
                existing.map(|r| r.version),
            )
            .await?;
    } else if existing.is_none() || changed {
        return Err(AccessError::Invalid("client secret"));
    }
    for mapping in &input.config.mappings {
        if let Some(id) = &mapping.team_id
            && a.store().get_in(&tx, "teams", id).await?.is_none()
        {
            return Err(AccessError::Invalid("mapped team"));
        }
    }
    let saved = a
        .store()
        .put_in(
            &tx,
            "oidc",
            "default",
            serde_json::json!(input.config),
            old.map(|r| r.version),
        )
        .await?;
    tx.commit().await?;
    crate::login_guard::invalidate_discovery_cache();
    Ok(bochi_ai_wire_session::OidcIssuerStateData {
        incarnation: saved.incarnation,
        version: saved.version,
        config: input.config,
        client_secret_configured: true,
    })
}
