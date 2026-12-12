use super::{Fixture, cookie, fixture};
use crate::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const CLAIM: &str = "urn:zitadel:iam:org:project:101:roles";
const TRUSTED: &str = "220";

async fn configured() -> (App, Fixture, Value) {
    let provider = fixture().await;
    let app = App::new().await;
    let (status, _, _) = app
        .request(
            "POST",
            "/api/admin/teams",
            &headers(ADMIN),
            json!({"id":"members","data":{"models":[]}}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let config = json!({
        "enabled":true, "issuer":provider.issuer.url, "ca_pem":provider.ca,
        "client_id":"console", "client_secret":"client-secret",
        "scopes":"openid urn:zitadel:iam:org:projects:roles urn:zitadel:iam:org:project:id:101:aud",
        "groups_claim":CLAIM, "zitadel_organization_id":TRUSTED,
        "mappings":[
            {"group":"admin", "role":"gateway_admin", "team_id":null},
            {"group":"user", "role":"member", "team_id":"members"}
        ]
    });
    let (status, _, saved) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["zitadel_organization_id"], TRUSTED);
    (app, provider, config)
}

async fn sign_in(app: &App, provider: &Fixture, userinfo: Value) -> Result<HeaderMap, StatusCode> {
    *provider.issuer.userinfo.lock().unwrap() = userinfo;
    let (status, redirect, _) = app
        .request("GET", "/api/auth/login", &HeaderMap::new(), Value::Null)
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let authorization = url::Url::parse(redirect["location"].to_str().unwrap()).unwrap();
    let query: BTreeMap<_, _> = authorization.query_pairs().into_owned().collect();
    *provider.issuer.challenge.lock().unwrap() = query["code_challenge"].clone();
    let callback = format!(
        "/api/auth/callback?state={}&code=one-time-code",
        query["state"]
    );
    let (status, response, _) = app
        .request("GET", &callback, &cookie(&redirect), Value::Null)
        .await;
    if status == StatusCode::SEE_OTHER {
        Ok(cookie(&response))
    } else {
        assert!(!response.contains_key("set-cookie"));
        Err(status)
    }
}

#[tokio::test]
async fn console_roles_require_the_configured_project_and_granting_organization() {
    let (app, provider, _) = configured().await;
    let session = sign_in(
        &app,
        &provider,
        json!({"sub":"owner", (CLAIM):{"admin":{(TRUSTED):"trusted.example"}}}),
    )
    .await
    .unwrap();
    let (status, _, admin) = app
        .request("GET", "/api/session", &session, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(admin["role"], "gateway_admin");
    assert_eq!(
        app.request("GET", "/api/auth/config", &session, Value::Null)
            .await
            .0,
        StatusCode::OK
    );

    let session = sign_in(&app, &provider, json!({
        "sub":"member",
        "urn:zitadel:iam:org:project:202:roles":{"admin":{(TRUSTED):"trusted.example"}},
        (CLAIM):[{"admin":{"330":"external.example"}},{"user":{"330":"external.example",(TRUSTED):"trusted.example"}}]
    })).await.unwrap();
    let (status, _, member) = app
        .request("GET", "/api/session", &session, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(member["role"], "member");
    assert_eq!(member["team_id"], "members");
    assert_eq!(
        app.request("GET", "/api/auth/config", &session, Value::Null)
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    for userinfo in [
        json!({"sub":"foreign",(CLAIM):{"admin":{"330":"trusted.example"}}}),
        json!({"sub":"wrong-project","urn:zitadel:iam:org:project:roles":{"admin":{(TRUSTED):"trusted.example"}}}),
    ] {
        assert_eq!(
            sign_in(&app, &provider, userinfo).await.unwrap_err(),
            StatusCode::FORBIDDEN
        );
    }
}

#[tokio::test]
async fn structured_grants_require_an_opted_in_issuer_and_complete_bounded_claims() {
    let (app, provider, mut config) = configured().await;
    let oversized: serde_json::Map<_, _> = (0..513)
        .map(|i| (i.to_string(), json!("issuer.example")))
        .collect();
    for invalid in [
        json!(["admin"]),
        json!([{"admin":{(TRUSTED):"trusted.example"}},{"user":[TRUSTED]}]),
        json!({"admin":{(TRUSTED):null}}),
        json!({"admin":oversized}),
    ] {
        let denied = sign_in(&app, &provider, json!({"sub":"invalid",(CLAIM):invalid})).await;
        assert_eq!(denied.unwrap_err(), StatusCode::SERVICE_UNAVAILABLE);
    }

    config["zitadel_organization_id"] = json!("*");
    let (status, _, _) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    config["zitadel_organization_id"] = json!(TRUSTED);
    config["groups_claim"] = json!("groups");
    let (status, _, _) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    config["zitadel_organization_id"] = Value::Null;
    let (status, _, _) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        sign_in(
            &app,
            &provider,
            json!({"sub":"unscoped","groups":{"admin":{(TRUSTED):"trusted.example"}}})
        )
        .await
        .unwrap_err(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(app.store.list("sessions").await.unwrap().is_empty());
}
