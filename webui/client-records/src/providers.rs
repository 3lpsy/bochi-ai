use bochi_ai_webui_client::{ApiError, get_with_params, post, segment, write_json};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_providers::{
    ProviderCatalogEntryData, ProviderConnectionTestData, ProviderCredentialUpdateData,
    ProviderCredentialUpdateResultData, ProviderData, ProviderModelsData, ProviderStoreData,
    ProviderUpdateData,
};

const PATH: &str = "/api/admin/records/providers";

pub async fn list(params: &RecordListParams) -> Result<Vec<ProviderData>, ApiError> {
    get_with_params(PATH, params).await
}
/// Every record, for pickers.
pub async fn choices() -> Result<Vec<ProviderData>, ApiError> {
    crate::records::choices(PATH).await
}
pub async fn create(input: &ProviderStoreData) -> Result<ProviderData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("POST", PATH, input).await
}
pub async fn update(id: &str, input: &ProviderUpdateData) -> Result<ProviderData, ApiError> {
    crate::invalid::ensure_valid(input)?;
    write_json("PUT", &format!("{PATH}/{}", segment(id)), input).await
}

pub async fn test_connection(id: &str) -> Result<ProviderConnectionTestData, ApiError> {
    post(&format!("/api/admin/providers/{}/test", segment(id))).await
}

pub async fn update_credential(
    id: &str,
    input: &ProviderCredentialUpdateData,
) -> Result<ProviderCredentialUpdateResultData, ApiError> {
    write_json(
        "POST",
        &format!("/api/admin/providers/{}/credential", segment(id)),
        input,
    )
    .await
}

pub async fn get(id: &str) -> Result<ProviderData, ApiError> {
    bochi_ai_webui_client::get(&format!("{PATH}/{}", segment(id))).await
}

/// The tiles of the new-provider and connect-subscription pickers, subscriptions first.
pub async fn catalog() -> Result<Vec<ProviderCatalogEntryData>, ApiError> {
    bochi_ai_webui_client::get("/api/admin/provider-catalog").await
}

/// The upstream models a provider serves, or the catalog's list where it has no listing.
pub async fn models(id: &str) -> Result<ProviderModelsData, ApiError> {
    bochi_ai_webui_client::get(&format!("/api/admin/providers/{}/models", segment(id))).await
}

pub async fn remove(id: &str, version: i64) -> Result<(), ApiError> {
    bochi_ai_webui_client::delete_with_params(
        &format!("{PATH}/{}", segment(id)),
        &bochi_ai_wire_meta::RecordDeleteParams { version },
    )
    .await
}

/// Whether an API key is stored for the provider; the key itself never comes back.
pub async fn credential_state(
    id: &str,
) -> Result<bochi_ai_wire_meta::CredentialStateData, ApiError> {
    bochi_ai_webui_client::get(&format!("/api/admin/providers/{}/credential", segment(id))).await
}
