use bochi_ai_webui_client::{ApiError, get, post_bearer, post_empty};
use bochi_ai_wire_rum::BrowserRumConfigData;
use bochi_ai_wire_session::{AuthStatusData, ConsoleSessionData};

pub async fn current() -> Result<ConsoleSessionData, ApiError> {
    get("/api/session").await
}

/// Public: whether OIDC sign-in works and whether the bootstrap token is still needed.
pub async fn auth_status() -> Result<AuthStatusData, ApiError> {
    get("/api/auth/status").await
}

pub async fn bootstrap(token: &str) -> Result<(), ApiError> {
    post_bearer("/api/auth/bootstrap", token).await
}

pub async fn logout() -> Result<(), ApiError> {
    post_empty("/api/auth/logout").await
}

pub async fn rum_config() -> Result<BrowserRumConfigData, ApiError> {
    get("/api/admin/rum-config").await
}
