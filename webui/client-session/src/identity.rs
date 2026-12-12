use bochi_ai_webui_client::{ApiError, get, write_json};
use bochi_ai_wire_session::{
    OidcIssuerConfigData, OidcIssuerConfigUpdateData, OidcMappingPreviewData,
    OidcMappingPreviewRequestData,
};

pub async fn issuer() -> Result<OidcIssuerConfigData, ApiError> {
    get("/api/auth/config").await
}

pub async fn update_issuer(
    update: &OidcIssuerConfigUpdateData,
) -> Result<OidcIssuerConfigData, ApiError> {
    write_json("PUT", "/api/auth/config", update).await
}

pub async fn mapping_preview(
    input: &OidcMappingPreviewRequestData,
) -> Result<OidcMappingPreviewData, ApiError> {
    write_json("POST", "/api/auth/mapping-preview", input).await
}
