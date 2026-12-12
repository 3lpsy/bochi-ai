use crate::Settings;
use axum::{Extension, Json, extract::State, http::header};
use bochi_ai_wire_rum::{BrowserRumConfigData, BrowserRumOptionsData};
use sha2::{Digest, Sha256};

pub async fn config(
    State(settings): State<Settings>,
    Extension(user): Extension<String>,
) -> (
    [(header::HeaderName, &'static str); 1],
    Json<BrowserRumConfigData>,
) {
    let response = if settings.enabled {
        let mut digest = Sha256::new();
        digest.update(settings.organization.as_bytes());
        digest.update([0]);
        digest.update(user.as_bytes());
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&digest.finalize()[..16]);
        BrowserRumConfigData {
            user: Some(uuid::Uuid::from_bytes(bytes).to_string()),
            rum: Some(BrowserRumOptionsData {
                enabled: settings.enabled,
                organization: settings.organization,
                client_token: settings.client_token,
                site: settings.site,
                service: settings.service,
                env: settings.env,
                session_sample_rate: settings.session_sample_rate,
                version: env!("CARGO_PKG_VERSION").into(),
            }),
        }
    } else {
        BrowserRumConfigData {
            user: None,
            rum: None,
        }
    };
    (
        [(header::CACHE_CONTROL, "private, no-store")],
        Json(response),
    )
}
