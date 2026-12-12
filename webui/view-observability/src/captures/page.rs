use super::{
    detail::CaptureDetail,
    filters::CaptureFilters,
    list::CaptureList,
    scroll,
    storage::Storage,
    workspace::{SearchState, Workspace, use_capture_search},
};
use crate::request_header::RequestHeader;
use bochi_ai_webui_paths::{param, with_param};
use bochi_ai_wire_request_captures::RequestCaptureSearchData;
use dioxus::prelude::*;

#[component]
pub fn FullRequests(route: String) -> Element {
    let mut workspace = use_context::<Workspace>();
    let mut state = workspace.results;
    let url = route.trim_end_matches('?').to_owned();
    use_effect(use_reactive((&url,), move |(url,)| {
        let previous = workspace.origin.peek().clone();
        if search_url(&previous) != search_url(&url) {
            let seed = RequestCaptureSearchData {
                model: param(&url, "model"),
                user_id: param(&url, "user"),
                ..Default::default()
            };
            state.draft.set(seed.clone());
            state.applied.set(seed);
            state.cursors.set(vec![None]);
            state.checkpoint.set(None);
            state.list_scroll.set(0.0);
        }
        let selected = param(&url, "capture");
        if *state.selected.peek() != selected {
            state.reading.set(selected.is_some());
            state.selected.set(selected);
        }
        workspace.from_results.set(false);
        workspace.origin.set(url);
    }));
    use_effect(move || {
        let position = if *state.reading.peek() {
            *state.reader_scroll.peek()
        } else {
            *state.list_scroll.peek()
        };
        if position > 0.0 {
            scroll::after_render(position);
        }
    });
    rsx! { CaptureBrowser { state, conversation: None } }
}

#[component]
pub fn Conversation(id: String, query: String) -> Element {
    let route = format!("?{query}");
    let mut workspace = use_context::<Workspace>();
    let mut state = use_capture_search(&route, Some(id.clone()), !*workspace.from_results.peek());
    let mut current_id = use_signal(|| id.clone());
    use_effect(use_reactive((&id,), move |(id,)| {
        if *current_id.peek() != id {
            current_id.set(id);
            workspace.from_results.set(false);
        }
    }));
    use_drop(move || {
        workspace.from_results.set(false);
    });
    use_effect(use_reactive((&query,), move |(query,)| {
        let selected = param(&format!("?{query}"), "turn");
        if *state.selected.peek() != selected {
            state.reading.set(selected.is_some());
            state.selected.set(selected);
        }
    }));
    rsx! { CaptureBrowser { state, conversation: Some(id) } }
}

#[component]
fn CaptureBrowser(mut state: SearchState, conversation: Option<String>) -> Element {
    let mut workspace = use_context::<Workspace>();
    let turns = conversation.is_some();
    let mut change = use_signal(|| 0_u32);
    let Workspace {
        mut stats,
        names,
        users,
        ..
    } = workspace;
    let names = names.read().clone().unwrap_or_default();
    let users = users.read().clone().unwrap_or_default();
    let selection_param = if turns { "turn" } else { "capture" };
    let select = move |id: String| {
        state.list_scroll.set(scroll::position());
        state.reader_scroll.set(0.0);
        state.selected.set(Some(id.clone()));
        state.reading.set(true);
        let next = with_param(
            &with_param(&history().current_route(), selection_param, Some(&id)),
            "details",
            None,
        );
        navigator().replace(next);
        scroll::reader_top();
    };
    let back = move |_| {
        if *workspace.from_results.peek() {
            workspace.from_results.set(false);
            navigator().go_back();
        } else {
            navigator().push("/requests/full");
        }
    };
    rsx! {
        RequestHeader { full: true, actions: rsx! { Link { to: "/settings", class: "button", "Logging settings" } } }
        div { class: if (state.reading)() { "capture-console reading" } else { "capture-console" },
            "data-rum-action": "Full request logs",
            div { class: "capture-tools",
                Storage { stats }
                CaptureFilters { draft: state.draft, conversation: turns, names: names.clone(), users: users.clone(),
                    onsearch: move |query| {
                        let next = sync_search_route(&history().current_route(), selection_param, !turns, &query);
                        state.applied.set(query);
                        state.cursors.set(vec![None]);
                        state.checkpoint.set(None);
                        state.selected.set(None);
                        state.reading.set(false);
                        // Record the synced URL before replace so FullRequests keeps non-URL filters intact.
                        if !turns {
                            workspace.origin.set(next.clone());
                        }
                        navigator().replace(next);
                        change += 1;
                    }
                }
            }
            div { class: "capture-layout",
                section { class: "capture-results",
                    div { class: "capture-toolbar",
                        h2 { if turns { "Conversation turns" } else { "Results" } }
                        if turns { button { class: "button", onclick: back, "Back to search" } }
                    }
                    CaptureList { params: (state.applied)(), change: change(), selected: (state.selected)(),
                        names: names.clone(), users: users.clone(), turns, onselect: select,
                        cursors: state.cursors, checkpoint: state.checkpoint }
                }
                section { class: "capture-reader", aria_label: "Captured request",
                    if let Some(id) = (state.selected)() {
                        div { key: "{id}",
                        button { class: "button capture-back", onclick: move |_| {
                            state.reading.set(false);
                            scroll::after_render(*state.list_scroll.peek());
                        }, if turns { "Back to turns" } else { "Back to results" } }
                        CaptureDetail { id, names, users, conversation, raw: workspace.raw,
                            onconversation: move |_| {
                                workspace.from_results.set(true);
                                state.reader_scroll.set(scroll::position());
                            },
                            onrestore: move |_| { change += 1; stats.restart(); }
                        }
                        }
                    } else {
                        p { class: "capture-empty", if turns { "Select a turn to read its messages." } else { "Select a request to read its messages." } }
                    }
                }
            }
        }
    }
}

/// Drops transient selection/drawer params and fragments so filter changes compare cleanly.
fn search_url(route: &str) -> String {
    let base = route.split('#').next().unwrap_or(route);
    let without_capture = with_param(base, "capture", None);
    with_param(&without_capture, "details", None)
}

/// Clears selection/drawer params and, on `/requests/full`, mirrors model/user filters into the URL.
fn sync_search_route(
    route: &str,
    selection_param: &str,
    sync_filters: bool,
    query: &RequestCaptureSearchData,
) -> String {
    let cleared = with_param(&with_param(route, selection_param, None), "details", None);
    if !sync_filters {
        return cleared;
    }
    let with_model = with_param(&cleared, "model", query.model.as_deref());
    with_param(&with_model, "user", query.user_id.as_deref())
}

#[cfg(test)]
mod tests {
    use super::{search_url, sync_search_route};
    use bochi_ai_wire_request_captures::RequestCaptureSearchData;

    #[test]
    fn search_url_ignores_selection_and_details_drawer_state() {
        assert_eq!(
            search_url("/requests/full?model=gpt-4&capture=req-1&details=1"),
            "/requests/full?model=gpt-4"
        );
        assert_eq!(
            search_url("/requests/full?model=gpt-4"),
            search_url("/requests/full?model=gpt-4&capture=req-2&details=1#top")
        );
    }

    #[test]
    fn sync_search_route_updates_model_and_user_params_on_full_requests() {
        let query = RequestCaptureSearchData {
            model: Some("gpt-5".into()),
            user_id: Some("usr-2".into()),
            ..Default::default()
        };
        assert_eq!(
            sync_search_route(
                "/requests/full?model=gpt-4&capture=req-1&details=1",
                "capture",
                true,
                &query,
            ),
            "/requests/full?model=gpt-5&user=usr-2"
        );
        let cleared = RequestCaptureSearchData::default();
        assert_eq!(
            sync_search_route(
                "/requests/full?model=gpt-5&user=usr-2&capture=req-1",
                "capture",
                true,
                &cleared,
            ),
            "/requests/full"
        );
        assert_eq!(
            sync_search_route(
                "/requests/conversations/c1?turn=req-1&details=1",
                "turn",
                false,
                &query,
            ),
            "/requests/conversations/c1"
        );
    }
}
