use super::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use serde_json::json;

#[tokio::test]
async fn invalid_bearer_and_cross_site_cookie_cannot_mutate_the_console() {
    let app = App::new().await;
    let mut auth = headers(ADMIN);
    auth.insert("x-bochi-request", "1".parse().unwrap());
    auth.insert("origin", "https://gateway.example".parse().unwrap());
    let (status, reply, _) = app
        .request("POST", "/api/auth/bootstrap", &auth, json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
    let issued = reply["set-cookie"].to_str().unwrap();
    assert!(issued.contains("HttpOnly") && issued.contains("Secure"));
    let mut h = HeaderMap::new();
    h.insert("cookie", issued.split(';').next().unwrap().parse().unwrap());
    let (status, _, data) = app.request("GET", "/api/session", &h, json!(null)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(data["role"], "gateway_admin");
    h.insert("x-bochi-request", "1".parse().unwrap());
    h.insert("origin", "https://other.example".parse().unwrap());
    let (status, _, _) = app
        .request("POST", "/team/new", &h, json!({"team_id":"escape"}))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(app.store.get("teams", "escape").await.unwrap().is_none());
    h.extend(headers("wrong-token"));
    let (status, _, _) = app.request("GET", "/team/list", &h, json!(null)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
#[tokio::test]
async fn bootstrap_sessions_follow_the_configured_root_credential() {
    let mut app = App::new().await;
    let mut auth = headers(ADMIN);
    auth.insert("x-bochi-request", "1".parse().unwrap());
    let (_, response, _) = app
        .request("POST", "/api/auth/bootstrap", &auth, json!({}))
        .await;
    let cookie = response["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let mut browser = HeaderMap::new();
    browser.insert("cookie", cookie.parse().unwrap());

    for (credential, expected) in [
        (ADMIN, StatusCode::OK),
        (
            "a-different-bootstrap-credential-for-testing",
            StatusCode::UNAUTHORIZED,
        ),
    ] {
        let access =
            bochi_ai_access::Access::new(app.store.clone(), credential, "https://gateway.example")
                .unwrap();
        app.router = bochi_ai_routes::access::routes(access);
        assert_eq!(
            app.request("GET", "/api/session", &browser, json!(null))
                .await
                .0,
            expected
        );
    }
}

#[tokio::test]
async fn oidc_client_secret_stays_out_of_config_and_unbound_callback_is_rejected() {
    let app = App::new().await;
    let data = json!({"issuer":"https://identity.example","client_id":"console","client_secret":"fixture-secret","enabled":true,"groups_claim":"groups","mappings":[{"group":"operators","role":"gateway_admin","team_id":null}]});
    let (status, _, public) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), data)
        .await;
    assert_eq!(status, StatusCode::OK, "{public}");
    assert!(!public.to_string().contains("fixture-secret"));
    let encrypted = app
        .store
        .get("identity_secret", "default")
        .await
        .unwrap()
        .unwrap();
    assert_ne!(encrypted.data, "fixture-secret");
    let (status, _, _) = app
        .request(
            "GET",
            "/api/auth/callback?code=unused&state=invalid",
            &HeaderMap::new(),
            json!(null),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn mapping_preview_applies_live_team_and_user_ceilings_before_ranking() {
    let app = App::new().await;
    for team in ["a", "b"] {
        app.post("/team/new", json!({"team_id":team})).await;
    }
    app.post(
        "/user/new",
        json!({"user_id":"someone","team_id":"b","user_role":"member"}),
    )
    .await;
    let mut cfg = json!({"issuer":"https://id.example","client_id":"console","client_secret":"fixture","groups_claim":"groups","enabled":true,"mappings":[{"group":"beta","role":"team_admin","team_id":"b"},{"group":"alpha","role":"team_admin","team_id":"a"}]});
    let config_uri = "/api/auth/config";
    assert!(
        app.request("PUT", config_uri, &headers(ADMIN), cfg.clone())
            .await
            .0
            .is_success()
    );
    let claim = json!({"user_id":"someone","groups":["beta","alpha"]});
    let check = "/api/auth/mapping-preview";
    let res = app.post(check, claim.clone()).await;
    assert_eq!(
        res,
        json!({"matched":true,"role":"member","team_id":"b","group":"beta"})
    );
    app.post("/team/delete", json!({"team_ids":["b"]})).await;
    assert_eq!(app.post(check, claim.clone()).await["matched"], false);
    cfg["enabled"] = json!(false);
    assert!(
        app.request("PUT", config_uri, &headers(ADMIN), cfg)
            .await
            .0
            .is_success()
    );
    assert_eq!(
        app.post(check, json!({"groups":["alpha"]})).await["matched"],
        false
    );
}
