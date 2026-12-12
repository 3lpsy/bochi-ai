use super::{body::RawBody, filters::Owners, messages::BodyMessages, storage::bytes};
use crate::{lookups::Names, request_detail::RequestDrawer};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_usage::captures;
use bochi_ai_webui_format::absolute_time;
use bochi_ai_webui_kit_core::{ErrorState, Id, Skeleton};
use bochi_ai_webui_paths::{Resource, param, with_param};
use bochi_ai_wire_request_captures::CaptureBodySide;
use dioxus::prelude::*;

#[component]
pub(super) fn CaptureDetail(
    id: String,
    names: Names,
    users: Owners,
    conversation: Option<String>,
    mut raw: Signal<bool>,
    onconversation: EventHandler<()>,
    onrestore: EventHandler<()>,
) -> Element {
    let mut detail = use_resource(use_reactive((&id,), |(id,)| async move {
        captures::detail(&id).await
    }));
    let details_open = use_memo(|| is_details_open(&router().full_route_string()));
    let mut pushed = use_signal(|| false);
    let mut restoring = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let binding = detail.read();
    let result = match &*binding {
        None => return rsx! { Skeleton {} Skeleton { width: "80%" } },
        Some(Err(ApiError::Rejected(404, _))) => {
            return rsx! { p { role: "status", "No retained capture for this request." } };
        }
        Some(Err(e)) => {
            return rsx! { ErrorState { message: e.to_string(), onretry: move |_| detail.restart() } };
        }
        Some(Ok(result)) => result,
    };
    let summary = &result.summary;
    if conversation.is_some() && conversation != summary.conversation_id {
        return rsx! { p { role: "status", "This request does not belong to this conversation." } };
    }
    let captured = summary.captured_at.format("%Y-%m-%d %H:%M:%S UTC");
    let owner = summary.user_id.as_ref();
    let restore_id = id.clone();
    let restore = move |_| {
        if *restoring.peek() {
            return;
        }
        restoring.set(true);
        error.set(None);
        let id = restore_id.clone();
        spawn(async move {
            match captures::restore(&id).await {
                Ok(restored) => {
                    detail.set(Some(Ok(restored)));
                    onrestore.call(());
                }
                Err(e) => error.set(Some(e.to_string())),
            }
            restoring.set(false);
        });
    };
    rsx! {
        div { class: "capture-title",
            h2 { "{summary.model}" }
            Id { value: id.clone(), head: 7, tail: 5 }
        }
        div { class: "capture-meta",
            span { "{names.team(&summary.team)} · {names.key(&summary.key)}" }
            if let Some(owner) = owner { Link { to: Resource::Users.detail(owner), "{users.get(owner).unwrap_or(owner)}" } }
            time { datetime: "{summary.captured_at.to_rfc3339()}", "{captured}" }
            span { class: if summary.status >= 400 { "capture-status bad" } else { "capture-status" }, "HTTP {summary.status}" }
        }
        div { class: "capture-toolbar",
            if conversation.is_none() && let Some(scope) = &summary.conversation_id {
                Link { class: "button", to: with_param(&format!("/requests/conversations/{scope}"), "turn", Some(&id)),
                    onclick: move |_| onconversation.call(()), "View conversation" }
            }
            button { class: "button", r#type: "button", aria_haspopup: "dialog",
                onclick: move |_| {
                    if !*details_open.peek() {
                        pushed.set(true);
                        navigator().push(with_param(&history().current_route(), "details", Some("1")));
                    }
                },
                "Request details"
            }
        }
        if details_open() {
            RequestDrawer {
                id: id.clone(),
                names: names.clone(),
                show_capture_link: false,
                onclose: move |_| {
                    if *pushed.peek() {
                        pushed.set(false);
                        navigator().go_back();
                    } else {
                        navigator().replace(with_param(&history().current_route(), "details", None));
                    }
                },
            }
        }
        if let Some(content) = &result.content {
            div { class: "capture-mode", role: "group", aria_label: "Body display",
                button { r#type: "button", aria_pressed: !raw(), onclick: move |_| raw.set(false), "Messages" }
                button { r#type: "button", aria_pressed: raw(), onclick: move |_| raw.set(true), "Raw payload" }
            }
            if raw() {
                RawBody { id: id.clone(), side: CaptureBodySide::Request, first: content.request.clone() }
                RawBody { id: id.clone(), side: CaptureBodySide::Response, first: content.response.clone() }
            } else {
                BodyMessages { side: CaptureBodySide::Request, first: content.request.clone(), onraw: move |_| raw.set(true) }
                BodyMessages { side: CaptureBodySide::Response, first: content.response.clone(), onraw: move |_| raw.set(true) }
            }
        } else if summary.archived {
            h3 { "Archived request" }
            p { class: "muted", "Unarchive to read the request and response." }
            button { r#type: "button", class: "button primary", disabled: restoring(), onclick: restore,
                if restoring() { "Unarchiving…" } else { "Unarchive" } }
            if let Some(message) = error() { p { role: "alert", "{message}" } }
        }
        h3 { "Retention" }
        dl { class: "capture-retention",
            div { dt { if summary.archived { "Archived body" } else { "Current body" } }
                dd { title: "{summary.stored_bytes} bytes", "{bytes(summary.stored_bytes)}" } }
            if !summary.archived {
                div { dt { "Archive after" } dd { "{absolute_time(summary.archive_at)}" } }
            }
            div { dt { "Delete after" } dd { "{absolute_time(summary.prune_at)}" } }
        }
    }
}

fn is_details_open(route: &str) -> bool {
    param(route, "details").as_deref() == Some("1")
}

#[cfg(test)]
mod tests {
    use super::is_details_open;

    #[test]
    fn details_drawer_tracks_url_query_flag() {
        assert!(!is_details_open("/requests/full?capture=req-1"));
        assert!(!is_details_open("/requests/full?capture=req-1&details=0"));
        assert!(is_details_open("/requests/full?capture=req-1&details=1"));
        assert!(is_details_open(
            "/requests/conversations/c1?turn=req-1&details=1"
        ));
    }
}
