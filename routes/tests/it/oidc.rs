mod return_path;
mod zitadel;

use super::support::{ADMIN, App, headers};
use axum::{
    Json, Router,
    extract::{Form, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use axum_server::{Handle, tls_rustls::RustlsConfig};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    net::{SocketAddr, TcpListener},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone)]
struct Issuer {
    url: String,
    challenge: Arc<Mutex<String>>,
    exchanges: Arc<AtomicUsize>,
    userinfo: Arc<Mutex<Value>>,
}
struct Fixture {
    issuer: Issuer,
    ca: String,
    server: Handle<SocketAddr>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.shutdown();
    }
}
async fn fixture() -> Fixture {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let keys = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let ca = keys.cert.pem();
    let tls = RustlsConfig::from_der(
        vec![keys.cert.der().to_vec()],
        keys.key_pair.serialize_der(),
    )
    .await
    .unwrap();
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    socket.set_nonblocking(true).unwrap();
    let issuer = Issuer {
        url: format!("https://{}", socket.local_addr().unwrap()),
        challenge: Default::default(),
        exchanges: Default::default(),
        userinfo: Arc::new(Mutex::new(
            json!({"sub":"subject-4721","groups":["operators"]}),
        )),
    };
    let api = Router::new()
        .route("/.well-known/openid-configuration", get(metadata))
        .route("/token", post(token))
        .route("/userinfo", get(userinfo))
        .with_state(issuer.clone());
    let server = Handle::new();
    tokio::spawn(
        axum_server::from_tcp_rustls(socket, tls)
            .unwrap()
            .handle(server.clone())
            .serve(api.into_make_service()),
    );
    Fixture { issuer, ca, server }
}
async fn metadata(State(s): State<Issuer>) -> Json<Value> {
    Json(
        json!({"issuer":s.url,"authorization_endpoint":format!("{}/authorize",s.url),"token_endpoint":format!("{}/token",s.url),"userinfo_endpoint":format!("{}/userinfo",s.url)}),
    )
}
async fn token(
    State(s): State<Issuer>,
    headers: HeaderMap,
    Form(fields): Form<BTreeMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    s.exchanges.fetch_add(1, Ordering::Relaxed);
    let credential = format!("Basic {}", STANDARD.encode("console:client-secret"));
    let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(fields["code_verifier"].as_bytes()));
    if headers["authorization"] != credential
        || fields["code"] != "one-time-code"
        || fields["redirect_uri"] != "https://gateway.example/api/auth/callback"
        || fields["grant_type"] != "authorization_code"
        || *s.challenge.lock().unwrap() != hash
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(
        json!({"access_token":"access-fixture","token_type":"Bearer"}),
    ))
}
async fn userinfo(State(issuer): State<Issuer>, h: HeaderMap) -> Result<Json<Value>, StatusCode> {
    if h["authorization"] != "Bearer access-fixture" {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(issuer.userinfo.lock().unwrap().clone()))
}
fn cookie(response: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    out.insert(
        "cookie",
        response["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .parse()
            .unwrap(),
    );
    out
}
#[tokio::test]
async fn issuer_authenticates_subject_with_pkce_and_config_changes_revoke_the_session() {
    let provider = fixture().await;
    let app = App::new().await;
    let mut config = json!({"issuer":provider.issuer.url,"ca_pem":provider.ca,"client_id":"console","client_secret":"client-secret","enabled":true,"groups_claim":"groups","mappings":[{"group":"operators","role":"gateway_admin","team_id":null}]});
    assert!(
        app.request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
            .await
            .0
            .is_success()
    );
    let (status, response, _) = app
        .request("GET", "/api/auth/login", &HeaderMap::new(), Value::Null)
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let url = url::Url::parse(response["location"].to_str().unwrap()).unwrap();
    let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["code_challenge_method"], "S256");
    *provider.issuer.challenge.lock().unwrap() = query["code_challenge"].clone();
    let binding = cookie(&response);
    let callback = format!(
        "/api/auth/callback?state={}&code=one-time-code",
        query["state"]
    );
    assert_eq!(
        app.request("GET", &callback, &HeaderMap::new(), Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (status, response, _) = app.request("GET", &callback, &binding, Value::Null).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let session = cookie(&response);
    assert_eq!(
        app.request("GET", &callback, &binding, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, _, principal) = app
        .request("GET", "/api/session", &session, Value::Null)
        .await;
    assert!(status.is_success());
    assert_eq!(principal["role"], "gateway_admin");
    assert!(principal["user_id"].as_str().unwrap().starts_with("oidc-"));
    config["enabled"] = json!(false);
    assert!(
        app.request("PUT", "/api/auth/config", &headers(ADMIN), config)
            .await
            .0
            .is_success()
    );
    assert_eq!(
        app.request("GET", "/api/session", &session, Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (_, _, issuer) = app
        .request("GET", "/api/admin/oidc", &headers(ADMIN), Value::Null)
        .await;
    let path = format!("/api/admin/oidc?version={}", issuer["version"]);
    assert_eq!(
        app.request("DELETE", &path, &headers(ADMIN), Value::Null)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.request("GET", "/api/session", &session, Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn replacing_an_issuer_during_login_prevents_exchange_at_either_provider() {
    let original = fixture().await;
    let next = fixture().await;
    let app = App::new().await;
    let mut cfg = json!({
        "issuer": original.issuer.url, "ca_pem": original.ca, "client_id":"console",
        "client_secret":"client-secret","enabled":true,"groups_claim":"groups"
    });
    assert_eq!(
        app.request("PUT", "/api/auth/config", &headers(ADMIN), cfg.clone())
            .await
            .0,
        StatusCode::OK
    );
    let (status, response, _) = app
        .request("GET", "/api/auth/login", &HeaderMap::new(), Value::Null)
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let binding = cookie(&response);
    let url = url::Url::parse(response["location"].to_str().unwrap()).unwrap();
    let fields: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    cfg["issuer"] = json!(next.issuer.url);
    cfg["ca_pem"] = json!(next.ca);
    cfg["client_secret"] = json!("replacement-secret");
    assert_eq!(
        app.request("PUT", "/api/auth/config", &headers(ADMIN), cfg)
            .await
            .0,
        StatusCode::OK
    );
    let callback = format!(
        "/api/auth/callback?state={}&code=one-time-code",
        fields["state"]
    );
    let (status, _, _) = app.request("GET", &callback, &binding, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for provider in [&original, &next] {
        assert_eq!(provider.issuer.exchanges.load(Ordering::Relaxed), 0);
    }
}

async fn auth_status(app: &App) -> (StatusCode, HeaderMap, Value) {
    app.request("GET", "/api/auth/status", &HeaderMap::new(), Value::Null)
        .await
}
#[tokio::test]
async fn auth_status_tracks_admin_sign_in_and_login_records_the_profile() {
    let provider = fixture().await;
    let app = App::new().await;
    let anonymous = HeaderMap::new();
    let (code, response, body) = auth_status(&app).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(response["cache-control"], "no-store");
    assert_eq!(
        body,
        json!({"oidc_enabled":false,"bootstrap_required":true})
    );
    let mut config = json!({"issuer":provider.issuer.url,"ca_pem":provider.ca,"client_id":"console","client_secret":"client-secret","enabled":true,"groups_claim":"groups","mappings":[{"group":"operators","role":"member","team_id":"default"}]});
    app.post("/team/new", json!({"team_id":"default","models":[]}))
        .await;
    let (code, _, saved) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(
        auth_status(&app).await.2,
        json!({"oidc_enabled":true,"bootstrap_required":true})
    );
    config["mappings"][0] = json!({"group":"operators","role":"gateway_admin","team_id":null});
    app.request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    let (_, _, body) = auth_status(&app).await;
    assert_eq!(
        body,
        json!({"oidc_enabled":true,"bootstrap_required":false})
    );
    assert!(!body.to_string().contains(&provider.issuer.url));
    config["display_name"] = json!("Example ID");
    app.request("PUT", "/api/auth/config", &headers(ADMIN), config.clone())
        .await;
    assert_eq!(auth_status(&app).await.2["provider_name"], "Example ID");
    config["display_name"] = json!(" padded ");
    let (code, _, _) = app
        .request("PUT", "/api/auth/config", &headers(ADMIN), config)
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);

    *provider.issuer.userinfo.lock().unwrap() = json!({"sub":"subject-4721","groups":["operators"],"email":"operator@example.com","preferred_username":"Operator One"});
    let (_, redirect, _) = app
        .request("GET", "/api/auth/login", &anonymous, Value::Null)
        .await;
    let url = url::Url::parse(redirect["location"].to_str().unwrap()).unwrap();
    let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    *provider.issuer.challenge.lock().unwrap() = query["code_challenge"].clone();
    let callback = format!(
        "/api/auth/callback?state={}&code=one-time-code",
        query["state"]
    );
    let (code, response, _) = app
        .request("GET", &callback, &cookie(&redirect), Value::Null)
        .await;
    assert_eq!(code, StatusCode::SEE_OTHER);
    let (_, _, principal) = app
        .request("GET", "/api/session", &cookie(&response), Value::Null)
        .await;
    let user_path = format!(
        "/api/admin/users/{}",
        principal["user_id"].as_str().unwrap()
    );
    let (_, _, user) = app
        .request("GET", &user_path, &headers(ADMIN), Value::Null)
        .await;
    assert_eq!(user["data"]["email"], "operator@example.com");
    assert_eq!(user["data"]["name"], "Operator One");
    let signed_in: chrono::DateTime<chrono::Utc> =
        serde_json::from_value(user["data"]["last_sign_in_at"].clone()).unwrap();
    assert!(chrono::Utc::now() - signed_in < chrono::Duration::minutes(1));
}
