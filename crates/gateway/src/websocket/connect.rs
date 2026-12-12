use super::upgrade::MAX_MESSAGE;
use crate::{Gateway, error::Failure, upstream::upstream_url};
use axum::http::StatusCode;
use bochi_ai_subscriptions::{Destination, note_failure};
use bochi_ai_trace_context::{Operation, Unit, note_status};
use std::time::Duration;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Error, client::IntoClientRequest, protocol::WebSocketConfig},
};
pub(super) type Peer = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// Opens the upstream socket as one `model.connect` client span.
pub(super) async fn open(g: &Gateway, dst: &Destination, path: &str) -> Result<Peer, Failure> {
    Unit::new(Operation::ModelConnect)
        .with_destination(&dst.provider_kind)
        .with_model(&dst.upstream_model)
        .run_result(handshake(g, dst, path))
        .await
}

async fn handshake(g: &Gateway, dst: &Destination, path: &str) -> Result<Peer, Failure> {
    let mut url = upstream_url(dst, path, None)?;
    url.set_scheme("wss").map_err(|_| Failure::upstream())?;
    let realtime = path == "/v1/realtime";
    if realtime {
        url.query_pairs_mut()
            .append_pair("model", &dst.upstream_model);
    }
    let mut req = url
        .as_str()
        .into_client_request()
        .map_err(|_| Failure::upstream())?;
    if let Some(token) = &dst.token {
        let value = if dst.auth_header == "authorization" {
            format!("Bearer {token}")
        } else {
            token.clone()
        };
        req.headers_mut().insert(
            dst.auth_header,
            value.parse().map_err(|_| Failure::upstream())?,
        );
    }
    if let Some(account) = dst
        .account_id
        .as_ref()
        .filter(|_| dst.provider_kind == "codex")
    {
        req.headers_mut().insert(
            "chatgpt-account-id",
            account.parse().map_err(|_| Failure::upstream())?,
        );
    }
    if dst.provider_kind == "codex" {
        req.headers_mut().insert(
            "openai-beta",
            "responses_websockets=2026-02-06".parse().unwrap(),
        );
    }
    let config = WebSocketConfig::default()
        .max_frame_size(Some(MAX_MESSAGE))
        .max_message_size(Some(MAX_MESSAGE));
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        tokio_tungstenite::connect_async_tls_with_config(
            req,
            Some(config),
            true,
            Some(tokio_tungstenite::Connector::Rustls(g.ws_tls.clone())),
        ),
    )
    .await;
    match result {
        Ok(Ok((socket, reply))) => {
            note_status(reply.status().as_u16());
            Ok(socket)
        }
        Ok(Err(Error::Http(reply))) => {
            let status = reply.status().as_u16();
            note_status(status);
            if dst.provider_kind == "codex" {
                let delay = reply
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok()?.parse().ok());
                let _ = note_failure(&g.store, dst, status, delay).await;
            }
            Err(Failure::Reject(
                StatusCode::BAD_GATEWAY,
                "upstream WebSocket handshake rejected",
            ))
        }
        _ => Err(Failure::upstream()),
    }
}
