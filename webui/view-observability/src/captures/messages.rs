use super::body::{notes, title};
use bochi_ai_capture_text::{Message, messages};
use bochi_ai_webui_format::label;
use bochi_ai_wire_request_captures::{CaptureBodySide, RequestCaptureBodyData};
use dioxus::prelude::*;

const MAX_READABLE_BYTES: u64 = 256 * 1024;
const PREVIEW_CHARS: usize = 1200;

#[component]
pub(super) fn BodyMessages(
    side: CaptureBodySide,
    first: RequestCaptureBodyData,
    onraw: EventHandler<()>,
) -> Element {
    let title = title(side);
    let mut visible = use_signal(|| 16usize);
    let readable =
        !first.base64 && first.next_offset.is_none() && first.total_bytes <= MAX_READABLE_BYTES;
    let items = use_hook(|| {
        if readable {
            messages(&first.data)
        } else {
            Vec::new()
        }
    });
    let empty = first.total_bytes == 0;
    let note = notes(&first);
    let skip = items.len().saturating_sub(visible());
    rsx! {
        {note}
        if items.is_empty() {
            section { class: "capture-message",
                h3 { "{title}" }
                if empty { p { class: "muted", "Empty body" } }
                else {
                    if first.base64 { p { class: "muted", "Binary body." } }
                    else if !readable { p { class: "muted", "This body is too large for the message reader." } }
                    button { class: "capture-link", onclick: move |_| onraw.call(()), "Read raw {title.to_lowercase()}" }
                }
            }
        }
        if skip > 0 {
            button { class: "capture-link", onclick: move |_| visible += 16, "Show earlier messages ({skip})" }
        }
        for (index, message) in items.iter().enumerate().skip(skip) {
            MessageText { key: "{index}", message: message.clone() }
        }
    }
}

#[component]
fn MessageText(message: Message) -> Element {
    let mut expanded = use_signal(|| false);
    let cutoff = message
        .text
        .char_indices()
        .nth(PREVIEW_CHARS)
        .map(|(index, _)| index);
    let role = label(&message.role);
    let shown = match cutoff {
        Some(end) if !expanded() => &message.text[..end],
        _ => &message.text,
    };
    rsx! {
        section { class: "capture-message",
            h3 { "{role}" }
            p { "{shown}" if cutoff.is_some() && !expanded() { "…" } }
            if cutoff.is_some() {
                button { class: "capture-link", aria_expanded: expanded(), onclick: move |_| expanded.toggle(),
                    if expanded() { "Show less" } else { "Show full message" } }
            }
        }
    }
}
