use axum::{
    body::Body,
    extract::{OriginalUri, Path, State},
    http::{HeaderMap, Request, StatusCode},
    response::Response,
};
use bochi_ai_extractors::ModelCaller;
use bochi_ai_gateway::{Failure, Gateway, dispatch, stored_response};

pub async fn forward(
    State(g): State<Gateway>,
    OriginalUri(uri): OriginalUri,
    ModelCaller { key, headers }: ModelCaller,
    req: Request<Body>,
) -> Result<Response, Failure> {
    let (parts, body) = req.into_parts();
    if let Some(response) = stored_response(&g, &key, &parts.method, &uri).await? {
        return Ok(response);
    }
    dispatch(g, key, parts.method, uri, headers, body, None).await
}
pub async fn playground(
    State(g): State<Gateway>,
    Path(model): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, Failure> {
    let key_id = headers
        .get("x-bochi-key-id")
        .and_then(|h| h.to_str().ok())
        .ok_or(Failure::invalid("select a virtual key"))?;
    let key = g.access().key_for_operator(key_id, &model).await?;
    let endpoint = headers
        .get("x-bochi-endpoint")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("/v1/chat/completions");
    if !bochi_ai_route_catalog::is_inference(endpoint) {
        return Err(Failure::Reject(
            StatusCode::BAD_REQUEST,
            "select a model endpoint",
        ));
    }
    let uri = endpoint
        .parse()
        .map_err(|_| Failure::invalid("invalid model endpoint"))?;
    dispatch(
        g,
        key,
        axum::http::Method::POST,
        uri,
        headers,
        body,
        Some(model),
    )
    .await
}
