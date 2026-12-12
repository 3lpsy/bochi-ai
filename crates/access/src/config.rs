use crate::{Access, AccessError, validation::decode};
use bochi_ai_wire_session::{AuthStatusData, ConsoleRole, OidcIssuerConfigData};
use sea_orm::{ConnectionTrait, TransactionTrait};

impl Access {
    pub async fn issuer_settings(
        &self,
        db: &impl ConnectionTrait,
    ) -> Result<Option<(i64, OidcIssuerConfigData)>, AccessError> {
        self.store
            .get_in(db, "oidc", "default")
            .await?
            .map(|row| Ok((row.version, decode(row.data)?)))
            .transpose()
    }
    /// What an anonymous visitor may learn: whether OIDC sign-in works and can reach admin.
    pub async fn auth_status(&self) -> Result<AuthStatusData, AccessError> {
        let tx = self.store.db().begin().await?;
        let issuer = self.issuer_settings(&tx).await?;
        let secret = self.store.get_in(&tx, "identity_secret", "default").await?;
        tx.commit().await?;
        let ready = issuer.filter(|(_, cfg)| cfg.enabled && secret.is_some());
        let oidc_enabled = ready.is_some();
        let admin_mapped = ready.as_ref().is_some_and(|(_, cfg)| {
            cfg.mappings
                .iter()
                .any(|m| m.role == ConsoleRole::GatewayAdmin)
        });
        let provider_name = ready.and_then(|(_, cfg)| {
            cfg.display_name
                .or_else(|| cfg.zitadel_organization_id.map(|_| "Zitadel".into()))
        });
        Ok(AuthStatusData {
            oidc_enabled,
            bootstrap_required: !admin_mapped,
            provider_name,
        })
    }
}
