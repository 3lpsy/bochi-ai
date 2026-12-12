use super::{relay, session::Session};
use crate::{Gateway, error::Failure};
use axum::{
    extract::{
        OriginalUri, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use bochi_ai_trace_context::{Carried, Operation, Unit};
use bochi_ai_wire_meta::is_valid_id;
use serde_json::Value;
use std::time::Duration;

pub(super) const MAX_MESSAGE: usize = 4 * 1024 * 1024;
pub async fn upgrade(
    State(g): State<Gateway>,
    OriginalUri(uri): OriginalUri,
    bochi_ai_extractors::ModelCaller { key, headers }: bochi_ai_extractors::ModelCaller,
    ws: WebSocketUpgrade,
) -> Result<Response, Failure> {
    let mut hints = Vec::new();
    for value in headers.get_all("x-bochi-model") {
        hints.push(
            value
                .to_str()
                .map_err(|_| Failure::invalid("invalid model alias"))?
                .to_owned(),
        );
    }
    for (k, v) in url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes()) {
        if k == "model" {
            hints.push(v.into_owned());
        } else {
            return Err(Failure::invalid("unknown WebSocket query parameter"));
        }
    }
    let alias = hints.first().cloned();
    if hints
        .iter()
        .any(|v| !is_valid_id(v) || Some(v) != alias.as_ref())
    {
        return Err(Failure::invalid("invalid or conflicting model alias"));
    }
    if alias
        .as_deref()
        .is_some_and(|m| !bochi_ai_guards::is_model_allowed(&key.allowed_models, m))
    {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    let realtime = uri.path() == "/v1/realtime";
    let session_id = bochi_ai_extractors::session_id(&headers);
    let affinity = session_id.as_deref().map(|v| format!("{}:{v}", key.key_id));
    let mut auth = HeaderMap::new();
    auth.insert("authorization", headers["authorization"].clone());
    if let Some(agent) = headers.get("user-agent") {
        auth.insert("user-agent", agent.clone());
    }
    if let Some(id) = session_id {
        auth.insert(
            "x-bochi-session",
            id.parse()
                .map_err(|_| Failure::invalid("invalid session identifier"))?,
        );
    }
    let policy = crate::models::policy(&g, &key).await?;
    let permit = g.limits.admit(&key.team_id, &policy, 0)?;
    let upgrade = ws.max_message_size(MAX_MESSAGE).max_frame_size(MAX_MESSAGE);
    // The socket is served after the upgrade's response, as one span of the request's trace.
    let parent = Carried::current();
    let socket = Unit::new(Operation::GatewaySocket).with_team(&key.team_id);
    if let Some(alias) = alias {
        let (s, peer) =
            Session::open(g, auth, alias, realtime, affinity.as_deref(), permit).await?;
        Ok(upgrade
            .on_upgrade(move |down| {
                let relayed = socket.run_result(relay::run(s, down, peer, None));
                parent.run(async move {
                    let _ = relayed.await;
                })
            })
            .into_response())
    } else if realtime {
        Err(Failure::invalid(
            "Realtime requires a model on the handshake",
        ))
    } else {
        Ok(upgrade
            .on_upgrade(move |mut down| {
                let relayed = socket.run_result(async move {
                    let Ok(Ok(event)) =
                        tokio::time::timeout(Duration::from_secs(15), first(&mut down)).await
                    else {
                        relay::error(
                            &mut down,
                            Failure::invalid("first frame must create a response with a model"),
                            None,
                        )
                        .await;
                        return Err("first frame missing");
                    };
                    let Some(alias) = event["model"].as_str().filter(|s| is_valid_id(s)) else {
                        relay::error(
                            &mut down,
                            Failure::invalid("first frame requires a valid model"),
                            None,
                        )
                        .await;
                        return Err("first frame names no model");
                    };
                    match Session::open(g, auth, alias.into(), false, affinity.as_deref(), permit)
                        .await
                    {
                        Ok((s, peer)) => relay::run(s, down, peer, Some(event)).await,
                        Err(e) => {
                            relay::error(&mut down, e, None).await;
                            Err("session refused")
                        }
                    }
                });
                parent.run(async move {
                    let _ = relayed.await;
                })
            })
            .into_response())
    }
}
async fn first(down: &mut WebSocket) -> Result<Value, ()> {
    loop {
        match down.recv().await {
            Some(Ok(Message::Text(raw))) => {
                let event: Value = serde_json::from_slice(raw.as_bytes()).map_err(|_| ())?;
                return (event["type"] == "response.create")
                    .then_some(event)
                    .ok_or(());
            }
            Some(Ok(Message::Ping(data))) => {
                down.send(Message::Pong(data)).await.map_err(|_| ())?
            }
            Some(Ok(Message::Pong(_))) => {}
            _ => return Err(()),
        }
    }
}
