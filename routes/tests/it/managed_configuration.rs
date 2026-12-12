use super::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use bochi_ai_wire_meta::CredentialStateData;
use bochi_ai_wire_session::OidcIssuerStateData;
use serde_json::{Value, json};

async fn app() -> App {
    let mut app = App::new().await;
    let gateway =
        bochi_ai_gateway::Gateway::new(app.store.clone(), app.access.clone(), None, None).unwrap();
    app.router = bochi_ai_routes::api(
        app.store.clone(),
        app.access.clone(),
        gateway,
        None,
        Default::default(),
    );
    app
}

async fn call(app: &App, method: &str, path: &str, data: Value, expected: StatusCode) -> Value {
    let (status, _, response) = app.request(method, path, &headers(ADMIN), data).await;
    assert_eq!(status, expected, "{method} {path}: {response}");
    response
}

async fn state(app: &App, path: &str) -> CredentialStateData {
    let value = call(app, "GET", path, Value::Null, StatusCode::OK).await;
    assert_eq!(value.as_object().unwrap().len(), 2);
    serde_json::from_value(value).unwrap()
}

#[tokio::test]
async fn oidc_changes_require_the_observed_revision_and_remove_the_secret_atomically() {
    let app = app().await;
    let path = "/api/admin/oidc";
    let config = json!({"enabled":true,"issuer":"https://login.example","client_id":"bochiclient","groups_claim":"roles"});
    let first = json!({"version":0,"config":config,"client_secret":"issuer-secret-sentinel"});
    assert_eq!(
        app.request("PUT", path, &HeaderMap::new(), first.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    call(&app, "GET", path, Value::Null, StatusCode::NOT_FOUND).await;
    let public = call(&app, "PUT", path, first.clone(), StatusCode::OK).await;
    assert!(!public.to_string().contains("issuer-secret-sentinel"));
    let saved: OidcIssuerStateData = serde_json::from_value(public.clone()).unwrap();
    assert!(saved.version > 0 && saved.client_secret_configured);
    let stored = app.store.get("oidc", "default").await.unwrap().unwrap();
    assert_eq!(saved.incarnation, stored.incarnation);
    assert_eq!(
        call(&app, "GET", path, Value::Null, StatusCode::OK).await,
        public
    );
    call(&app, "PUT", path, first.clone(), StatusCode::CONFLICT).await;
    let secret = app
        .store
        .get("identity_secret", "default")
        .await
        .unwrap()
        .unwrap();
    assert!(!secret.data.to_string().contains("issuer-secret-sentinel"));
    let mut replacement = config.clone();
    replacement["issuer"] = json!("https://other.example");
    call(
        &app,
        "PUT",
        path,
        json!({"version":saved.version,"config":replacement}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let updated = call(
        &app,
        "PUT",
        path,
        json!({"version":saved.version,"config":config}),
        StatusCode::OK,
    )
    .await;
    assert_eq!(updated["incarnation"], saved.incarnation);
    assert_eq!(
        app.store
            .get("identity_secret", "default")
            .await
            .unwrap()
            .unwrap()
            .version,
        secret.version
    );
    call(
        &app,
        "DELETE",
        &format!("{path}?version={}", saved.version),
        Value::Null,
        StatusCode::CONFLICT,
    )
    .await;
    call(
        &app,
        "DELETE",
        &format!("{path}?version={}", updated["version"]),
        Value::Null,
        StatusCode::NO_CONTENT,
    )
    .await;
    assert!(
        app.store
            .get("identity_secret", "default")
            .await
            .unwrap()
            .is_none()
    );
    call(&app, "GET", path, Value::Null, StatusCode::NOT_FOUND).await;
    assert_eq!(
        call(&app, "GET", "/api/auth/config", Value::Null, StatusCode::OK).await["enabled"],
        false
    );
    let recreated = call(&app, "PUT", path, first, StatusCode::OK).await;
    let current: OidcIssuerStateData = serde_json::from_value(recreated.clone()).unwrap();
    assert_ne!(current.incarnation, saved.incarnation);
    assert!(current.version > updated["version"].as_i64().unwrap());
    assert_eq!(
        call(&app, "GET", path, Value::Null, StatusCode::OK).await,
        recreated
    );
    call(
        &app,
        "DELETE",
        &format!("{path}?version={}", saved.version),
        Value::Null,
        StatusCode::CONFLICT,
    )
    .await;
}

#[tokio::test]
async fn provider_credential_generations_fence_owners_deletions_and_out_of_band_updates() {
    let app = app().await;
    let path = "/api/admin/providers/peer/credential";
    let fields = json!({"kind":"compatible","base_url":"https://peer.example/v1","auth":"bearer"});
    call(&app, "GET", path, Value::Null, StatusCode::NOT_FOUND).await;
    let owner = app
        .store
        .put("providers", "peer", fields.clone(), None)
        .await
        .unwrap();
    let empty = state(&app, path).await;
    assert!(!empty.configured);
    let malformed = call(
        &app,
        "PUT",
        path,
        json!({"generation":empty.generation,"token":{"echo-secret-sentinel":true}}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert!(!malformed.to_string().contains("sentinel"));
    let body = json!({"generation":empty.generation,"token":"provider-secret-sentinel"});
    let admin = headers(ADMIN);
    let (a, b) = tokio::join!(
        app.request("PUT", path, &admin, body.clone()),
        app.request("PUT", path, &admin, body.clone())
    );
    assert!(matches!(
        (a.0, b.0),
        (StatusCode::OK, StatusCode::CONFLICT) | (StatusCode::CONFLICT, StatusCode::OK)
    ));
    let saved = state(&app, path).await;
    assert!(saved.configured);
    assert_ne!(saved.generation, empty.generation);
    app.post(path, json!({"token":"replacement-sentinel"}))
        .await;
    let replaced = state(&app, path).await;
    assert!(replaced.configured);
    assert_ne!(replaced.generation, saved.generation);
    call(
        &app,
        "DELETE",
        &format!("{path}?generation={}", saved.generation),
        Value::Null,
        StatusCode::CONFLICT,
    )
    .await;
    let mut moved = fields.clone();
    moved["base_url"] = json!("https://new.example/v1");
    let record_path = "/api/admin/records/providers/peer";
    let changed = call(
        &app,
        "PUT",
        record_path,
        json!({"version":owner.version,"data":moved}),
        StatusCode::OK,
    )
    .await;
    let restored = call(
        &app,
        "PUT",
        record_path,
        json!({"version":changed["version"],"data":fields}),
        StatusCode::OK,
    )
    .await;
    let invalidated = state(&app, path).await;
    assert!(!invalidated.configured);
    assert_ne!(replaced.generation, invalidated.generation);
    call(
        &app,
        "PUT",
        path,
        json!({"generation":replaced.generation,"token":"stale"}),
        StatusCode::CONFLICT,
    )
    .await;
    let enrolled = call(
        &app,
        "PUT",
        path,
        json!({"generation":invalidated.generation,"token":"replacement-sentinel"}),
        StatusCode::OK,
    )
    .await;
    call(
        &app,
        "DELETE",
        &format!(
            "{path}?generation={}",
            enrolled["generation"].as_str().unwrap()
        ),
        Value::Null,
        StatusCode::NO_CONTENT,
    )
    .await;
    let cleared = state(&app, path).await;
    assert!(!cleared.configured);
    assert_ne!(cleared.generation, enrolled["generation"].as_str().unwrap());
    app.store
        .delete("providers", "peer", restored["version"].as_i64().unwrap())
        .await
        .unwrap();
    app.store
        .put("providers", "peer", fields, None)
        .await
        .unwrap();
    assert_ne!(state(&app, path).await.generation, cleared.generation);
    call(&app, "PUT", path, body, StatusCode::CONFLICT).await;
    let audit = call(
        &app,
        "GET",
        "/api/admin/audit?limit=100",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert!(
        audit["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["event"] == "credential_removed" && r["resource_id"] == "peer")
    );
    assert!(!audit.to_string().contains("sentinel"));
}

#[tokio::test]
async fn subscription_enrollment_is_private_and_bound_to_the_account_and_provider() {
    let app = app().await;
    let path = "/api/admin/subscriptions/sub/credential";
    let provider = app
        .store
        .put(
            "providers",
            "codex",
            json!({"kind":"codex","oauth_client_id":"one"}),
            None,
        )
        .await
        .unwrap();
    let account = app
        .store
        .put(
            "subscriptions",
            "sub",
            json!({"provider":"codex","plan":"pro"}),
            None,
        )
        .await
        .unwrap();
    let initial = state(&app, path).await;
    assert!(!initial.configured);
    let creds =
        json!({"access_token":"enrollment-secret-sentinel","refresh_token":"refresh-sentinel"});
    let body = json!({"generation":initial.generation,"credential":creds});
    let key = app.mint().await;
    assert_eq!(
        app.request(
            "PUT",
            path,
            &headers(key["key"].as_str().unwrap()),
            body.clone()
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let mut bootstrap = headers(ADMIN);
    bootstrap.insert("origin", "https://gateway.example".parse().unwrap());
    bootstrap.insert("x-bochi-request", "1".parse().unwrap());
    let (status, cookies, _) = app
        .request("POST", "/api/auth/bootstrap", &bootstrap, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK);
    let mut cross_origin = HeaderMap::new();
    cross_origin.insert("x-bochi-request", "1".parse().unwrap());
    cross_origin.insert(
        "cookie",
        cookies["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    cross_origin.insert("origin", "https://other.example".parse().unwrap());
    assert_eq!(
        app.request("PUT", path, &cross_origin, body.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    call(&app, "PUT", path, body.clone(), StatusCode::OK).await;
    let saved = state(&app, path).await;
    assert!(saved.configured);
    assert!(
        !app.store
            .get("sub_secret", &account.incarnation)
            .await
            .unwrap()
            .unwrap()
            .data
            .to_string()
            .contains("sentinel")
    );
    app.post(
        "/api/admin/subscriptions/import",
        json!({"kind":"codex","into":{"account":"sub"},"credential":creds}),
    )
    .await;
    let imported = state(&app, path).await;
    assert_ne!(imported.generation, saved.generation);
    call(&app, "PUT", path, body, StatusCode::CONFLICT).await;
    let provider_path = "/api/admin/records/providers/codex";
    let changed = call(
        &app,
        "PUT",
        provider_path,
        json!({"version":provider.version,"data":{"kind":"codex","oauth_client_id":"two"}}),
        StatusCode::OK,
    )
    .await;
    call(
        &app,
        "PUT",
        provider_path,
        json!({"version":changed["version"],"data":{"kind":"codex","oauth_client_id":"one"}}),
        StatusCode::OK,
    )
    .await;
    let unbound = state(&app, path).await;
    assert!(!unbound.configured);
    call(
        &app,
        "DELETE",
        &format!("{path}?generation={}", unbound.generation),
        Value::Null,
        StatusCode::NO_CONTENT,
    )
    .await;
    let cleared = state(&app, path).await;
    assert!(!cleared.configured);
    assert_eq!(cleared.generation, unbound.generation);
    let stale = json!({"generation":initial.generation,"credential":creds});
    call(&app, "PUT", path, stale, StatusCode::CONFLICT).await;
}
