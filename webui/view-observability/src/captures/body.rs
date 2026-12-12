use bochi_ai_webui_client_usage::captures;
use bochi_ai_webui_kit_core::{ErrorState, Skeleton};
use bochi_ai_wire_request_captures::{CaptureBodySide, RequestCaptureBodyData};
use dioxus::prelude::*;

pub(super) fn title(side: CaptureBodySide) -> &'static str {
    match side {
        CaptureBodySide::Request => "Request",
        CaptureBodySide::Response => "Response",
    }
}

pub(super) fn notes(body: &RequestCaptureBodyData) -> Element {
    rsx! {
        if body.truncated { p { class: "capture-note", "Only part of this body was captured." } }
        if let Some(note) = &body.note { p { class: "capture-note", "{note}" } }
    }
}

#[component]
pub(super) fn RawBody(id: String, side: CaptureBodySide, first: RequestCaptureBodyData) -> Element {
    let offsets = use_signal(Vec::<u64>::new);
    let offset = offsets.read().last().copied();
    let label = title(side);
    rsx! {
        section { class: "capture-raw", aria_label: "{label} payload",
            h3 { "{label}" }
            {notes(&first)}
            if let Some(n) = offset {
                BodyPage { key: "{n}", id, side, offset: n, offsets }
            } else {
                {raw_page(&first, offsets)}
            }
        }
    }
}

#[component]
fn BodyPage(id: String, side: CaptureBodySide, offset: u64, offsets: Signal<Vec<u64>>) -> Element {
    let mut page = use_resource(move || {
        let id = id.clone();
        async move { captures::body(&id, side, offset).await }
    });
    match &*page.read() {
        Some(Ok(body)) => raw_page(body, offsets),
        Some(Err(e)) => rsx! {
            ErrorState { message: e.to_string(), onretry: move |_| page.restart() }
            button { r#type: "button", onclick: move |_| { offsets.write().pop(); }, "Previous part" }
        },
        None => rsx! { Skeleton {} },
    }
}

fn raw_page(body: &RequestCaptureBodyData, mut offsets: Signal<Vec<u64>>) -> Element {
    let next = body.next_offset;
    let end = next.unwrap_or(body.total_bytes);
    rsx! {
        if body.base64 { p { class: "muted", "Binary body (base64)" } }
        if !body.data.is_empty() {
            pre { tabindex: "0", class: "capture-body", "{body.data}" }
        } else if body.note.is_none() {
            p { class: "muted", "Empty body" }
        }
        if next.is_some() || body.offset > 0 {
            nav { class: "capture-pager", aria_label: "Payload parts",
                button { r#type: "button", disabled: body.offset == 0, onclick: move |_| { offsets.write().pop(); }, "Previous part" }
                span { "Bytes {body.offset + 1}–{end} of {body.total_bytes}" }
                button { r#type: "button", disabled: next.is_none(), onclick: move |_| {
                    if let Some(offset) = next { offsets.write().push(offset); }
                }, "Next part" }
            }
        }
    }
}
