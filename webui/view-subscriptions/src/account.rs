use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{pools, providers, subscriptions};
use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_providers::{ProviderCatalogEntryData, ProviderKind, SubscriptionPlan};
use bochi_ai_wire_subscriptions::{SubscriptionAccountData, SubscriptionStatusData};
use std::collections::{BTreeMap, BTreeSet};

/// One account with its provider and health joined in, so cards and the detail page stay plain.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Account {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub email: Option<String>,
    pub provider_id: String,
    pub provider: String,
    pub kind: Option<ProviderKind>,
    pub provider_enabled: bool,
    pub plan: SubscriptionPlan,
    pub enabled: bool,
    pub status: Option<SubscriptionStatusData>,
    /// False when the status read failed, so a missing status means "unknown", not "signed out".
    pub status_read: bool,
    /// Whether any pool holds the account; `None` when the pools could not be read.
    pub pooled: Option<bool>,
    /// True when the provider catalog defines a CLI credential file that can be imported.
    pub can_import_credential: bool,
}

impl TableRow for Account {
    fn key(&self) -> String {
        self.id.clone()
    }
}

/// Provider ID to its name, kind and enabled flag.
type Providers = BTreeMap<String, (String, ProviderKind, bool)>;

impl Account {
    fn new(
        record: SubscriptionAccountData,
        providers: &Providers,
        statuses: Option<&[SubscriptionStatusData]>,
        pooled: Option<&BTreeSet<String>>,
        can_import_credential: bool,
    ) -> Self {
        let data = record.data;
        let provider = providers.get(&data.provider);
        Self {
            name: data
                .name
                .clone()
                .or_else(|| data.email.clone())
                .unwrap_or_else(|| record.id.clone()),
            status: statuses.and_then(|all| all.iter().find(|s| s.id == record.id).cloned()),
            status_read: statuses.is_some(),
            pooled: pooled.map(|members| members.contains(&record.id)),
            id: record.id,
            version: record.version,
            email: data.email,
            provider: provider.map_or_else(|| data.provider.clone(), |(name, ..)| name.clone()),
            kind: provider.map(|(_, kind, _)| *kind),
            provider_enabled: provider.is_none_or(|(_, _, enabled)| *enabled),
            provider_id: data.provider,
            plan: data.plan,
            enabled: data.enabled,
            can_import_credential,
        }
    }

    pub(crate) fn plan_label(&self) -> &'static str {
        self.plan.label()
    }

    /// In no pool, so no model can reach it: the wizard's last steps were never finished.
    pub(crate) fn is_setup_unfinished(&self) -> bool {
        self.pooled == Some(false)
    }

    /// True when Bochi can probe quota: active account and provider on Codex or Claude.
    pub(crate) fn is_quota_checkable(&self) -> bool {
        self.enabled
            && self.provider_enabled
            && matches!(self.kind, Some(ProviderKind::Codex | ProviderKind::Claude))
    }
}

async fn provider_map() -> Result<Providers, ApiError> {
    Ok(providers::choices()
        .await?
        .into_iter()
        .map(|p| {
            (
                p.id.clone(),
                (p.data.name.unwrap_or(p.id), p.data.kind, p.data.enabled),
            )
        })
        .collect())
}

// Every account some pool routes to. A failed read hides "Finish setup" rather than the list.
async fn pooled() -> Option<BTreeSet<String>> {
    let all = pools::choices().await.ok()?;
    Some(
        all.into_iter()
            .flat_map(|p| p.data.members.into_iter().map(|m| m.account))
            .collect(),
    )
}

/// Every account with health. A failed status read still lists the accounts.
pub(crate) async fn accounts() -> Result<Vec<Account>, ApiError> {
    let records = subscriptions::choices().await?;
    let providers = provider_map().await?;
    let statuses = subscriptions::status().await.ok();
    let pooled = pooled().await;
    let mut list = records
        .into_iter()
        .map(|record| {
            Account::new(
                record,
                &providers,
                statuses.as_deref(),
                pooled.as_ref(),
                false,
            )
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|a| a.name.to_lowercase());
    Ok(list)
}

pub(crate) async fn account(id: String) -> Result<Account, ApiError> {
    let record = subscriptions::get(&id).await?;
    let providers = provider_map().await?;
    let kind = providers
        .get(&record.data.provider)
        .map(|(_, kind, _)| *kind);
    let statuses = subscriptions::status().await.ok();
    let pooled = pooled().await;
    let can_import = catalog_entry(kind)
        .await
        .ok()
        .flatten()
        .and_then(|e| e.sign_in.and_then(|s| s.credential_file))
        .is_some();
    Ok(Account::new(
        record,
        &providers,
        statuses.as_deref(),
        pooled.as_ref(),
        can_import,
    ))
}

/// The catalog entry for a kind, for its paste hint and credential file location.
pub(crate) async fn catalog_entry(
    kind: Option<ProviderKind>,
) -> Result<Option<ProviderCatalogEntryData>, ApiError> {
    Ok(providers::catalog()
        .await?
        .into_iter()
        .find(|entry| Some(entry.kind) == kind && entry.sign_in.is_some()))
}

#[cfg(test)]
mod tests {
    use super::Account;
    use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};

    fn sample(kind: Option<ProviderKind>, enabled: bool, provider_enabled: bool) -> Account {
        Account {
            id: "a1".into(),
            version: 1,
            name: "Work".into(),
            email: None,
            provider_id: "p1".into(),
            provider: "Provider".into(),
            kind,
            provider_enabled,
            plan: SubscriptionPlan::Pro,
            enabled,
            status: None,
            status_read: true,
            pooled: Some(true),
            can_import_credential: false,
        }
    }

    #[test]
    fn only_active_codex_and_claude_accounts_can_check_quota() {
        assert!(sample(Some(ProviderKind::Claude), true, true).is_quota_checkable());
        assert!(sample(Some(ProviderKind::Codex), true, true).is_quota_checkable());
        assert!(!sample(Some(ProviderKind::Antigravity), true, true).is_quota_checkable());
        assert!(!sample(Some(ProviderKind::Claude), false, true).is_quota_checkable());
        assert!(!sample(Some(ProviderKind::Codex), true, false).is_quota_checkable());
    }
}
