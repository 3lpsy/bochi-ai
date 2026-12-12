use crate::{ProviderAuth, ProviderKind, SubscriptionPlan};
use serde::{Deserialize, Serialize};

/// How an operator gives Bochi access to a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderAuthStyle {
    /// Sign in with a consumer subscription through the provider's own OAuth client.
    Subscription,
    /// Paste an API key.
    ApiKey,
    /// No credential, such as a private inference server.
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanOptionData {
    pub plan: SubscriptionPlan,
    pub label: String,
}

/// The built-in sign-in for a subscription kind. The operator never types these values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProviderSignInData {
    /// Where the provider sends the browser after sign-in. Bochi cannot receive it, so the
    /// operator pastes that address back.
    pub redirect_uri: String,
    pub paste_hint: String,
    /// Where a desktop CLI keeps a credential file that `import` accepts.
    pub credential_file: Option<String>,
    /// A warning to show before sign-in, where the vendor's terms restrict this use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caution: Option<String>,
}

/// One tile of the "Add provider" and "Connect subscription" pickers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProviderCatalogEntryData {
    pub id: String,
    pub kind: ProviderKind,
    pub name: String,
    pub description: String,
    pub auth_style: ProviderAuthStyle,
    pub auth: ProviderAuth,
    /// Prefilled base URL. Subscription kinds use a fixed endpoint and omit it.
    pub base_url: Option<String>,
    /// The shape of a base URL that differs per customer, for the field's placeholder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url_template: Option<String>,
    pub base_url_required: bool,
    pub metered: bool,
    /// False where the vendor documents no model listing; the Models tab shows its presets.
    #[serde(default = "is_listed_by_default")]
    pub lists_models: bool,
    pub plans: Vec<PlanOptionData>,
    pub sign_in: Option<ProviderSignInData>,
}
impl bochi_ai_wire_meta::ResponsableData for ProviderCatalogEntryData {}
fn is_listed_by_default() -> bool {
    true
}

/// An upstream model a provider reports, or the catalog's list where the provider has no listing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProviderModelData {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_input_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderModelSource {
    /// Read from the provider's own model listing.
    Upstream,
    /// The provider has no listing Bochi can read; this is the built-in list.
    Catalog,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProviderModelsData {
    pub source: ProviderModelSource,
    pub models: Vec<ProviderModelData>,
}
impl bochi_ai_wire_meta::ResponsableData for ProviderModelsData {}
