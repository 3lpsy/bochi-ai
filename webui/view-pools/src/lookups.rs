use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{providers, subscriptions};
use bochi_ai_wire_providers::{ProviderAuth, ProviderData, ProviderKind};
use bochi_ai_wire_subscriptions::SubscriptionAccountData;
use std::collections::BTreeMap;

/// One provider as pool pages show it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProviderInfo {
    pub name: String,
    pub kind: ProviderKind,
    pub metered: bool,
    pub auth: ProviderAuth,
}

impl ProviderInfo {
    /// Matches the gateway rule for pool fallbacks: metered compatible provider with an API key.
    pub(crate) fn is_fallback_eligible(&self) -> bool {
        self.kind == ProviderKind::Compatible && self.metered && self.auth != ProviderAuth::None
    }
}

/// Every provider by ID, for the provider and fallback pickers and list cells.
pub(crate) async fn providers() -> Result<BTreeMap<String, ProviderInfo>, ApiError> {
    Ok(providers::choices().await?.into_iter().map(info).collect())
}

fn info(record: ProviderData) -> (String, ProviderInfo) {
    let p = record.data;
    let name = p.name.unwrap_or_else(|| record.id.clone());
    (
        record.id,
        ProviderInfo {
            name,
            kind: p.kind,
            metered: p.metered,
            auth: p.auth,
        },
    )
}

/// Every subscription account, for the members table.
pub(crate) async fn accounts() -> Result<Vec<SubscriptionAccountData>, ApiError> {
    subscriptions::choices().await
}

/// The account's display name: its name, else its email, else its ID.
pub(crate) fn account_name(account: &SubscriptionAccountData) -> String {
    account
        .data
        .name
        .clone()
        .or_else(|| account.data.email.clone())
        .unwrap_or_else(|| account.id.clone())
}

#[cfg(test)]
mod tests {
    use super::ProviderInfo;
    use bochi_ai_wire_providers::{ProviderAuth, ProviderKind};

    #[test]
    fn only_metered_authenticated_compatible_providers_are_eligible_fallbacks() {
        let mut p = ProviderInfo {
            name: "OpenAI".into(),
            kind: ProviderKind::Compatible,
            metered: true,
            auth: ProviderAuth::Bearer,
        };
        assert!(p.is_fallback_eligible());
        p.auth = ProviderAuth::None;
        assert!(!p.is_fallback_eligible());
        p.auth = ProviderAuth::Bearer;
        p.metered = false;
        assert!(!p.is_fallback_eligible());
        p.metered = true;
        p.kind = ProviderKind::Claude;
        assert!(!p.is_fallback_eligible());
    }
}
