use bochi_ai_trace_context::{
    OpenUnit, Operation, Unit, note_peer, note_resends, note_status, traceparent,
};
use reqwest::{RequestBuilder, Response};
use url::Url;

/// The host and port an upstream call is logged with, never its query.
pub(super) fn peer(url: &Url) -> Option<String> {
    url.host_str().map(|host| match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

/// Sends one attempt as a client span named for the endpoint. The span comes back open: the
/// attempt that serves the reply keeps it until the reply ends.
pub(crate) async fn send_attempt(
    send: RequestBuilder,
    kind: &str,
    model: &str,
    path: &str,
    provider_path: &str,
    peer: Option<String>,
    resends: u8,
) -> (OpenUnit, reqwest::Result<Response>) {
    let unit = Unit::new(Operation::for_model_path(path))
        .with_destination(kind)
        .with_model(model)
        .open();
    let is_compatible = kind == "compatible";
    let sent = unit.within(async {
        if let Some(peer) = &peer {
            note_peer(peer, Some(provider_path));
        }
        // The first attempt is not a resend and carries no count.
        if resends > 0 {
            note_resends(resends.into());
        }
        // Only a compatible upstream is the operator's own; a vendor gets no trace ids.
        let send = match traceparent().filter(|_| is_compatible) {
            Some(parent) => send.header("traceparent", parent),
            None => send,
        };
        let reply = send.send().await;
        if let Ok(reply) = &reply {
            note_status(reply.status().as_u16());
        }
        reply
    });
    let reply = sent.await;
    (unit, reply)
}
