use super::{connect::Peer, frames::Frames, session::Session};
use crate::error::Failure;
use axum::extract::ws::{Message as Frame, Utf8Bytes, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

pub(super) fn error_frame(err: &Failure, lane: Option<&str>) -> String {
    let (status, msg) = match err {
        Failure::Access(e) => (e.status().as_u16(), e.to_string()),
        Failure::Reject(c, m) => (c.as_u16(), (*m).into()),
        Failure::Store(_) => (503, "gateway storage unavailable".into()),
    };
    let mut body =
        json!({"type":"error","status":status,"error":{"type":"gateway_error","message":msg}});
    if let Some(id) = lane {
        body["stream_id"] = json!(id);
    }
    body.to_string()
}
pub(super) async fn error(down: &mut WebSocket, err: Failure, lane: Option<&str>) {
    let _ = down.send(Frame::Text(error_frame(&err, lane).into())).await;
}
async fn send(
    s: &Session,
    frames: &mut Frames,
    v: Value,
    raw: Option<Utf8Bytes>,
    down: &mut WebSocket,
    up: &mut Peer,
) -> bool {
    let lane = v["stream_id"].as_str().map(str::to_owned);
    match frames.client(s, v, raw, up).await {
        Ok(()) => true,
        Err(e) => {
            let fatal = matches!(&e, Failure::Access(_) | Failure::Store(_))
                || matches!(&e,Failure::Reject(status,_) if status.is_server_error());
            error(down, e, lane.as_deref()).await;
            !fatal
        }
    }
}
/// Relays one session until either side closes. `Err` says why it ended abnormally, for the
/// session's span; the client has already been told.
pub(super) async fn run(
    s: Session,
    mut down: WebSocket,
    mut up: Peer,
    first: Option<Value>,
) -> Result<(), &'static str> {
    let _lifetime = s.gateway.capture_work.ticket();
    let mut frames = Frames::new(&s);
    if s.realtime {
        let update = json!({"type":"session.update","session":{"type":"realtime","audio":{"input":{"turn_detection": null}}}});
        if up
            .send(Message::Text(update.to_string().into()))
            .await
            .is_err()
        {
            return Err("upstream socket closed");
        }
    }
    if let Some(v) = first
        && !send(&s, &mut frames, v, None, &mut down, &mut up).await
    {
        return Err("first frame refused");
    }
    let mut ending = Ok(());
    let lifetime = tokio::time::sleep(Duration::from_secs(3600));
    tokio::pin!(lifetime);
    loop {
        let turn_deadline = frames.deadline();
        let deadline = turn_deadline.unwrap_or(lifetime.deadline());
        tokio::select! {
            _=s.gateway.capture_work.stop.cancelled()=>break,
            _=tokio::time::sleep_until(deadline), if turn_deadline.is_some()=>{
                let failure = Failure::Reject(axum::http::StatusCode::GATEWAY_TIMEOUT,"WebSocket turn deadline reached");
                let frame = error_frame(&failure, None);
                frames.timeout(&frame).await;
                let _ = down.send(Frame::Text(frame.into())).await;
                ending = Err("turn deadline reached");
                break;
            },
            _=&mut lifetime=>break,
            incoming=down.recv()=>match incoming{
                Some(Ok(Frame::Text(text)))=>{
                    let Ok(v)=serde_json::from_slice(text.as_bytes())else{error(&mut down,Failure::invalid("expected JSON"),None).await;ending=Err("client frame is not JSON");break;};
                    if !send(&s,&mut frames,v,Some(text),&mut down,&mut up).await{ending=Err("client frame refused");break;}
                }
                Some(Ok(Frame::Ping(p)))=>if down.send(Frame::Pong(p)).await.is_err(){break;},
                Some(Ok(Frame::Pong(_)))=>{},
                _=>break
            },
            incoming=up.next()=>match incoming{
                Some(Ok(Message::Text(text)))=>{
                    let Ok(mut event)=serde_json::from_str::<Value>(text.as_str())else{ending=Err("upstream frame is not JSON");break};
                    if let Err(e)=frames.provider(&s,&mut event, &mut down).await{error(&mut down,e,None).await;ending=Err("upstream frame refused");break;}
                }
                Some(Ok(Message::Ping(p)))=>if up.send(Message::Pong(p)).await.is_err(){ending=Err("upstream socket closed");break},
                Some(Ok(Message::Pong(_)))=>{},
                _=>{ending=Err("upstream socket closed");break}
            }
        }
    }
    drop(frames);
    let _ = up.close(None).await;
    let _ = down.send(Frame::Close(None)).await;
    ending
}
