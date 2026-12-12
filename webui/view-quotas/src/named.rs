use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{providers, subscriptions};
use bochi_ai_wire_subscriptions::SubscriptionStatusData;

/// One account's status with the name people know it by, and the text search matches.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub status: SubscriptionStatusData,
    pub name: String,
    /// False for a paused account, which keeps its quota but takes no traffic.
    pub enabled: bool,
    /// True when the account and its provider are active and the provider reports readable quota.
    pub quota_checkable: bool,
    pub haystack: String,
}

impl Named {
    pub(crate) fn matches(&self, query: &str) -> bool {
        self.haystack.contains(&query.trim().to_lowercase())
    }
}

/// True when Bochi can probe quota: active account/provider on a kind that reports quota.
pub(crate) fn is_quota_checkable(
    account_enabled: bool,
    provider_enabled: bool,
    provider_kind: &str,
) -> bool {
    account_enabled && provider_enabled && matches!(provider_kind, "codex" | "claude")
}

/// Statuses joined with account names and emails, as the subscriptions page shows them.
pub(crate) async fn load() -> Result<Vec<Named>, ApiError> {
    let statuses = subscriptions::status().await?;
    let records = subscriptions::choices().await?;
    let providers = providers::choices().await.unwrap_or_default();
    let mut named = statuses
        .into_iter()
        .map(|status| {
            let record = records.iter().find(|r| r.id == status.id);
            let email = record.and_then(|r| r.data.email.clone());
            let name = record
                .and_then(|r| r.data.name.clone())
                .or_else(|| email.clone())
                .unwrap_or_else(|| status.id.clone());
            let enabled = record.is_none_or(|r| r.data.enabled);
            let quota_checkable = match record.and_then(|r| {
                providers
                    .iter()
                    .find(|p| p.id == r.data.provider)
                    .map(|p| (p.data.enabled, p.data.kind.name()))
            }) {
                Some((provider_enabled, kind)) => {
                    is_quota_checkable(enabled, provider_enabled, kind)
                }
                None => enabled,
            };
            let haystack =
                format!("{name} {} {}", email.unwrap_or_default(), status.id).to_lowercase();
            Named {
                enabled,
                quota_checkable,
                status,
                name,
                haystack,
            }
        })
        .collect::<Vec<_>>();
    named.sort_by_key(|n| n.name.to_lowercase());
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::is_quota_checkable;

    #[test]
    fn antigravity_and_paused_accounts_hide_quota_checks() {
        assert!(is_quota_checkable(true, true, "claude"));
        assert!(is_quota_checkable(true, true, "codex"));
        assert!(!is_quota_checkable(true, true, "antigravity"));
        assert!(!is_quota_checkable(false, true, "claude"));
        assert!(!is_quota_checkable(true, false, "codex"));
    }
}
