use super::{
    events::Reading,
    report::{Report, headers},
};
use crate::observation::InFlight;
use axum::{body::Body, http::StatusCode, response::Response};
use bochi_ai_continuations::Capture;
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use std::{
    io,
    pin::Pin,
    sync::{Arc, Mutex},
};

type Data = Pin<Box<dyn Stream<Item = Result<Bytes, io::Error>> + Send>>;

pub(crate) async fn relay(
    reply: reqwest::Response,
    mut flight: InFlight,
    mode: Option<bochi_ai_adapters::Reply>,
    capture: Option<Capture>,
) -> Response {
    let status = reply.status();
    let upstream_headers = reply.headers().clone();
    let compressed = upstream_headers
        .get_all("content-encoding")
        .iter()
        .any(|encoding| !encoding.as_bytes().eq_ignore_ascii_case(b"identity"));
    if compressed && let Some(log) = flight.content() {
        log.response
            .omit("Encoded response could not be checked for credential echoes");
    }
    let upstream_mime = upstream_headers
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("application/octet-stream");
    let translated = mode.filter(|m| status.is_success() && !m.is_passthrough());
    let mime = translated
        .map(|m| m.content_type())
        .unwrap_or(upstream_mime);
    let id = flight
        .trace
        .as_ref()
        .map(|t| t.request.clone())
        .unwrap_or_default();
    let path = flight
        .trace
        .as_ref()
        .map(|t| t.path.clone())
        .unwrap_or_default();
    let bodyless = matches!(
        status,
        StatusCode::NO_CONTENT | StatusCode::RESET_CONTENT | StatusCode::NOT_MODIFIED
    );
    let observed_mime = if bodyless { "" } else { upstream_mime };
    let reading = Arc::new(Mutex::new(Reading::new(observed_mime, &path, compressed)));
    flight.dispatched = status.is_success();
    flight.status = status.as_u16();
    let mut report = Report {
        flight: Some(flight),
        reading: reading.clone(),
        success: status.is_success(),
        delivered_terminal: false,
    };

    // Observe the provider stream before translation. Chat clients may omit the usage chunk.
    let stream = reply.bytes_stream().inspect(move |chunk| {
        if let Ok(bytes) = chunk {
            reading
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .chunk(bytes);
        }
    });
    let mut stream: Data = match translated {
        Some(plan) => Box::pin(
            bochi_ai_adapters::translate(plan, stream)
                .map(|r| r.map_err(|_| io::Error::other("upstream translation failed"))),
        ),
        None => Box::pin(stream.map(|r| r.map_err(|_| io::Error::other("upstream disconnected")))),
    };

    let capture = capture.filter(|_| status.is_success());
    let is_sse = mime
        .split(';')
        .next()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/event-stream"));
    let transform_events = translated.is_some() || capture.is_some();
    if (translated.is_some() || capture.is_some()) && !is_sse {
        let mut body = Vec::new();
        let mut valid = true;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(b) if body.len() + b.len() <= 32 * 1024 * 1024 => body.extend_from_slice(&b),
                _ => {
                    valid = false;
                    break;
                }
            }
        }
        let complete = report.reading().end();
        if !valid || body.is_empty() || !complete {
            return report
                .fail(
                    StatusCode::BAD_GATEWAY,
                    "Stream interrupted",
                    "upstream response was interrupted",
                    &id,
                )
                .await;
        }
        if let Some(history) = &capture {
            let Ok(mut object) = serde_json::from_slice(&body) else {
                return report
                    .fail(
                        StatusCode::BAD_GATEWAY,
                        "Stream interrupted",
                        "invalid upstream Response",
                        &id,
                    )
                    .await;
            };
            history.rewrite(&mut object);
            if let Err(err) = history.save(&object).await {
                return report
                    .fail(
                        err.status(),
                        "Response storage failed",
                        "could not store the response",
                        &id,
                    )
                    .await;
            }
            body = object.to_string().into_bytes();
        }
        report.record(&body).await;
        report.finish("Succeeded", None).await;
        let mut response = Response::new(Body::from(body));
        *response.status_mut() = status;
        headers(&mut response, &upstream_headers, mime, &id, false);
        return response;
    }

    if let Some(history) = capture {
        stream =
            Box::pin(bochi_ai_continuations::relay(history, stream).map(|chunk| {
                chunk.map_err(|_| io::Error::other("upstream response history failed"))
            }));
    }
    let mut delivered = (is_sse && transform_events).then(|| Reading::new(mime, &path, false));
    let body = async_stream::stream! {
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    report.delivered_terminal = match &mut delivered {
                        Some(events) => {
                            events.chunk(&bytes);
                            events.is_terminal()
                        }
                        None => report.reading().is_terminal(),
                    };
                    report.record_stream(&bytes).await;
                    yield Ok::<_, io::Error>(bytes);
                }
                Err(err) => {
                    report.finish("Stream interrupted",None).await;
                    yield Err(err);
                    return;
                }
            }
        }
        let complete = report.reading().end();
        let outcome = if !status.is_success() {
            "Upstream error"
        } else if complete {
            "Succeeded"
        } else {
            "Stream interrupted"
        };
        report.finish(outcome,None).await;
        if status.is_success() && !complete {
            yield Err(io::Error::other("upstream stream ended before completion"));
        }
    };
    let mut response = Response::new(Body::from_stream(body));
    *response.status_mut() = status;
    headers(
        &mut response,
        &upstream_headers,
        mime,
        &id,
        !transform_events,
    );
    if !transform_events {
        for name in ["content-range", "accept-ranges", "etag", "last-modified"] {
            if let Some(value) = upstream_headers.get(name) {
                response.headers_mut().insert(name, value.clone());
            }
        }
    }
    response
}
