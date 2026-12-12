use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
    response::{IntoResponse, Redirect, Response},
};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use std::path::PathBuf;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

pub fn router(
    store: RecordStore,
    access: Access,
    gateway: Gateway,
    web_root: PathBuf,
    organization_provider: Option<String>,
    rum: bochi_ai_rum_config::Settings,
) -> Router {
    let collect = if rum.enabled && !rum.site.is_empty() {
        format!(" https://{}", rum.site)
    } else {
        String::new()
    };
    bochi_ai_routes::api(store, access, gateway, organization_provider, rum)
        .fallback(move |req: Request<Body>| assets(web_root.clone(), collect.clone(), req))
}
async fn assets(root: PathBuf, collect: String, req: Request<Body>) -> Response {
    let path = req.uri().path();
    let prefix = path
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or_default();
    if !matches!(*req.method(), Method::GET | Method::HEAD)
        || matches!(
            prefix,
            "api" | "v1" | "v1beta" | "key" | "user" | "team" | "budget" | "spend" | "model"
        )
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(clean) = req
        .uri()
        .path_and_query()
        .and_then(|url| bochi_ai_wire_session::clean_playground_location(url.as_str()))
    {
        return (
            [
                ("cache-control", "no-store"),
                ("referrer-policy", "no-referrer"),
            ],
            Redirect::to(&clean),
        )
            .into_response();
    }
    // Any path that is not a bundle file is a console route, even one with a dot in a record ID.
    let result = ServeDir::new(&root)
        .fallback(ServeFile::new(root.join("index.html")))
        .oneshot(req)
        .await;
    let mut res = result.unwrap().into_response();
    res.headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    res.headers_mut()
        .insert("referrer-policy", "no-referrer".parse().unwrap());
    res.headers_mut().insert("content-security-policy",format!("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'{collect}; frame-ancestors 'none'; base-uri 'none'").parse().unwrap());
    res
}
