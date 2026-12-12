use super::{
    model_gateway::{ADMIN, ok},
    upstream::Upstream,
};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};
use tower::ServiceExt;

fn concrete(template: &str) -> String {
    let mut path = template.to_owned();
    while let Some(a) = path.find('{') {
        let b = path[a..].find('}').unwrap() + a;
        path.replace_range(a..=b, "assistant");
    }
    path
}

#[tokio::test]
async fn catalog_methods_paths_and_query_strings_reach_the_selected_tls_project() {
    let up = Upstream::serve().await;
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("db"), &[5; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let organization = Some("organization".to_string());
    let g = Gateway::new(
        store.clone(),
        access.clone(),
        Some(&up.ca),
        organization.clone(),
    )
    .unwrap();
    let app = bochi_ai_router::router(
        store,
        access,
        g,
        dir.path().into(),
        organization,
        Default::default(),
    );
    for id in ["team-project", "organization"] {
        ok(
            &app,
            "POST",
            "/api/admin/records/providers",
            ADMIN,
            json!({"id":id,"data":{"kind":"compatible","auth":"bearer","base_url":up.address}}),
        )
        .await;
        ok(
            &app,
            "POST",
            &format!("/api/admin/providers/{id}/credential"),
            ADMIN,
            json!({"token":"provider-fixture-token"}),
        )
        .await;
    }
    ok(
        &app,
        "POST",
        "/team/new",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"]}),
    )
    .await;
    ok(&app,"POST","/api/admin/records/models",ADMIN,json!({"id":"assistant","data":{"target":"provider:team-project","upstream_model":"actual-model","resource_team":"lab","max_output_tokens":8,"enabled":true}})).await;
    ok(
        &app,
        "POST",
        "/api/admin/records/policies",
        ADMIN,
        json!({"id":"lab","data":{"rpm":2000,"tpm":10000000}}),
    )
    .await;
    let mint = ok(
        &app,
        "POST",
        "/key/generate",
        ADMIN,
        json!({"team_id":"lab","models":["assistant"]}),
    )
    .await;
    let token = mint["key"].as_str().unwrap();
    for (method, template, _) in bochi_ai_route_catalog::OPENAI
        .iter()
        .chain(bochi_ai_route_catalog::NATIVE)
    {
        let path = concrete(template);
        let admin = path.starts_with("/v1/organization/");
        let credential = if admin { ADMIN } else { token };
        let req = Request::builder()
            .method(*method)
            .uri(&path)
            .header("authorization", format!("Bearer {credential}"))
            .header("x-bochi-model", "assistant")
            .header("content-type", "application/json")
            .body(if matches!(*method, "POST" | "PATCH") {
                Body::from("{}")
            } else {
                Body::empty()
            })
            .unwrap();
        let response = app.clone().oneshot(req).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        let message = String::from_utf8_lossy(&bytes);
        assert!(status.is_success(), "{method} {path}: {status} {message}");
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        if (*method == "GET" && path.starts_with("/v1/models"))
            || (*method == "POST" && path == "/v1/chat/completions")
        {
            continue;
        }
        assert_eq!(json["method"], *method, "{path}");
        let expected = if path.starts_with("/v1beta/models/") {
            path.replace("/assistant:", "/actual-model:")
        } else {
            path
        };
        assert_eq!(json["uri"], expected, "upstream target");
    }
}

#[tokio::test]
async fn documented_administrator_routes_reach_the_authorization_guard() {
    use super::model_gateway::send;
    use axum::http::StatusCode;
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("db"), &[23; 32])
        .await
        .unwrap();
    let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
    let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
    let app = bochi_ai_router::router(
        store,
        access,
        gateway,
        dir.path().into(),
        None,
        Default::default(),
    );
    let mut seen = HashSet::new();
    for &(verb, template, _) in bochi_ai_route_catalog::BOCHI {
        assert!(seen.insert((verb, template)), "duplicate {verb} {template}");
        if template.starts_with("/api/admin/")
            || matches!(template, "/api/auth/config" | "/api/auth/mapping-preview")
        {
            let path = concrete(template);
            let (status, _) = send(&app, verb, &path, "non-operator", Value::Null).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{verb} {template}");
        }
    }
}
