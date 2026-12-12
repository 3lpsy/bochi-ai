use super::filters::{Owners, owners};
use crate::lookups::{self, Names};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_usage::captures;
use bochi_ai_webui_paths::param;
use bochi_ai_wire_request_captures::RequestCaptureStorageData;
use bochi_ai_wire_request_captures::{RequestCaptureCursorData, RequestCaptureSearchData};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SearchState {
    pub draft: Signal<RequestCaptureSearchData>,
    pub applied: Signal<RequestCaptureSearchData>,
    pub selected: Signal<Option<String>>,
    pub reading: Signal<bool>,
    pub list_scroll: Signal<f64>,
    pub reader_scroll: Signal<f64>,
    pub cursors: Signal<Vec<Option<RequestCaptureCursorData>>>,
    pub checkpoint: Signal<Option<RequestCaptureCursorData>>,
}

pub(super) fn use_capture_search(
    route: &str,
    conversation: Option<String>,
    open_selected: bool,
) -> SearchState {
    let full = conversation.is_none();
    let selected = param(route, if full { "capture" } else { "turn" });
    let seed = RequestCaptureSearchData {
        conversation_id: conversation,
        model: param(route, "model"),
        user_id: param(route, "user"),
        ..Default::default()
    };
    SearchState {
        draft: use_signal(|| seed.clone()),
        applied: use_signal(|| seed),
        reading: use_signal(|| open_selected && selected.is_some()),
        selected: use_signal(|| selected),
        list_scroll: use_signal(|| 0.0),
        reader_scroll: use_signal(|| 0.0),
        cursors: use_signal(|| vec![None]),
        checkpoint: use_signal(|| None),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Workspace {
    pub results: SearchState,
    pub stats: Resource<Result<RequestCaptureStorageData, ApiError>>,
    pub names: Resource<Names>,
    pub users: Resource<Owners>,
    pub origin: Signal<String>,
    pub from_results: Signal<bool>,
    pub raw: Signal<bool>,
}

/// The full-log search and the reader mode survive navigation between results and conversations.
#[component]
pub fn CaptureWorkspace(children: Element) -> Element {
    let route = history().current_route();
    let origin = if route.split('?').next() == Some("/requests/full") {
        route
    } else {
        "/requests/full".to_owned()
    };
    let workspace = Workspace {
        results: use_capture_search(&origin, None, true),
        stats: use_resource(captures::stats),
        names: use_resource(lookups::names),
        users: use_resource(owners),
        origin: use_signal(|| origin),
        from_results: use_signal(|| false),
        raw: use_signal(|| false),
    };
    use_context_provider(|| workspace);
    rsx! { {children} }
}
