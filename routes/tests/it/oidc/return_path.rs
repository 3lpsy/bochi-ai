use super::{cookie, fixture};
use crate::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[tokio::test]
async fn login_returns_to_the_requested_console_path_and_refuses_other_origins() {
    let provider = fixture().await;
    let app = App::new().await;
    let config = json!({"issuer":provider.issuer.url,"ca_pem":provider.ca,"client_id":"console","client_secret":"client-secret","enabled":true,"groups_claim":"groups","mappings":[{"group":"operators","role":"gateway_admin","team_id":null}]});
    let (code, _, _) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config)
        .await;
    assert_eq!(code, StatusCode::OK);
    let anonymous = HeaderMap::new();
    for next in [
        "%2F%2Fevil.example",
        "https%3A%2F%2Fevil.example",
        "%2F%5Cevil.example",
        "%2Fapi%2Fadmin%2Fkeys",
    ] {
        let path = format!("/api/auth/login?next={next}");
        let (code, response, _) = app.request("GET", &path, &anonymous, Value::Null).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{next}");
        assert!(response.get("set-cookie").is_none(), "{next}");
    }
    let (code, redirect, _) = app
        .request(
            "GET",
            "/api/auth/login?next=%2Frequests%3Fkey%3Dvk-1",
            &anonymous,
            Value::Null,
        )
        .await;
    assert_eq!(code, StatusCode::SEE_OTHER);
    let url = url::Url::parse(redirect["location"].to_str().unwrap()).unwrap();
    let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    assert!(!url.as_str().contains("requests"));
    *provider.issuer.challenge.lock().unwrap() = query["code_challenge"].clone();
    let callback = format!(
        "/api/auth/callback?state={}&code=one-time-code",
        query["state"]
    );
    let (code, response, _) = app
        .request("GET", &callback, &cookie(&redirect), Value::Null)
        .await;
    assert_eq!(code, StatusCode::SEE_OTHER);
    assert_eq!(response["location"], "/requests?key=vk-1");
}
