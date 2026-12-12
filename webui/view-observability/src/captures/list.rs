use super::filters::Owners;
use crate::lookups::Names;
use bochi_ai_webui_client_usage::captures;
use bochi_ai_webui_format::absolute_time;
use bochi_ai_webui_kit_core::{ErrorState, Id};
use bochi_ai_wire_request_captures::{
    RequestCaptureCursorData, RequestCaptureSearchData, RequestCaptureSummaryData,
};
use dioxus::prelude::*;

const SCAN_BATCHES: usize = 12;

#[component]
pub(super) fn CaptureList(
    params: RequestCaptureSearchData,
    change: u32,
    selected: Option<String>,
    names: Names,
    users: Owners,
    turns: bool,
    onselect: EventHandler<String>,
    mut cursors: Signal<Vec<Option<RequestCaptureCursorData>>>,
    mut checkpoint: Signal<Option<RequestCaptureCursorData>>,
) -> Element {
    let mut page = use_resource(use_reactive((&params, &change), move |(mut query, _)| {
        let start = current_start(&cursors.read());
        query.before = checkpoint.peek().or(start);
        async move {
            let mut scanned = 0;
            loop {
                let batch_start = query.before;
                let result = captures::search(&query).await?;
                scanned += 1;
                if !result.items.is_empty() || result.next.is_none() {
                    // Remember where this results page actually started so remounts avoid empty rescans.
                    if !result.items.is_empty() {
                        checkpoint.set(batch_start);
                    }
                    return Ok::<_, bochi_ai_webui_client::ApiError>((batch_start, result));
                }
                // Each POST has a server-side scan budget. Resume after the last completed batch.
                checkpoint.set(result.next);
                if scanned >= SCAN_BATCHES {
                    return Ok((batch_start, result));
                }
                query.before = result.next;
            }
        }
    }));
    let state = page.state()();
    if state == UseResourceState::Pending {
        return rsx! { div { class: "capture-search-state",
            span { role: "status", "Searching captures…" }
            button { r#type: "button", onclick: move |_| page.cancel(), "Stop search" }
        } };
    }
    if state == UseResourceState::Stopped {
        return rsx! { div { class: "capture-search-state",
            span { role: "status", "Search stopped." }
            button { r#type: "button", onclick: move |_| page.restart(), "Continue search" }
        } };
    }
    let binding = page.read();
    let (page_start, result) = match &*binding {
        Some(Ok((page_start, result))) => (*page_start, result),
        Some(Err(e)) => {
            return rsx! { ErrorState { message: e.to_string(), onretry: move |_| page.restart() } };
        }
        None => return rsx! {},
    };
    let next = result.next;
    let paused = result.items.is_empty() && next.is_some();
    let newer = is_newer_available(&cursors.read());
    rsx! {
        if result.items.is_empty() {
            p { class: "capture-empty", role: "status",
                if paused { "No matches so far. Older captures remain." }
                else if turns && !params.search.is_empty() { "No matching turns in this conversation." }
                else if turns { "No retained turns in this conversation." }
                else { "No matching captures." }
            }
        }
        div { class: "capture-rows",
            for row in &result.items {
                {result_row(row, selected.as_deref(), &names, &users, turns, onselect)}
            }
        }
        if next.is_some() || newer {
            nav { class: "capture-pager", aria_label: if turns { "Conversation pages" } else { "Search result pages" },
                if newer {
                    button { r#type: "button", onclick: move |_| { checkpoint.set(None); pop_newer(&mut cursors.write()); }, "Newer" }
                }
                if paused {
                    button { r#type: "button", onclick: move |_| page.restart(), "Continue search" }
                } else if let Some(cursor) = next {
                    button { r#type: "button",
                        onclick: move |_| { checkpoint.set(None); push_older(&mut cursors.write(), page_start, cursor); }, "Older" }
                }
            }
        }
    }
}

fn current_start(cursors: &[Option<RequestCaptureCursorData>]) -> Option<RequestCaptureCursorData> {
    cursors.last().copied().flatten()
}

fn is_newer_available(cursors: &[Option<RequestCaptureCursorData>]) -> bool {
    cursors.len() > 1
}

/// Records the start cursor that yielded the current page before advancing to `next`.
fn push_older(
    cursors: &mut Vec<Option<RequestCaptureCursorData>>,
    page_start: Option<RequestCaptureCursorData>,
    next: RequestCaptureCursorData,
) {
    if let Some(current) = cursors.last_mut() {
        *current = page_start;
    } else {
        cursors.push(page_start);
    }
    cursors.push(Some(next));
}

fn pop_newer(cursors: &mut Vec<Option<RequestCaptureCursorData>>) {
    if cursors.len() > 1 {
        cursors.pop();
    }
}

fn result_row(
    row: &RequestCaptureSummaryData,
    selected: Option<&str>,
    names: &Names,
    users: &Owners,
    turns: bool,
    onselect: EventHandler<String>,
) -> Element {
    let id = row.request_id.clone();
    let current = selected == Some(&id);
    let owner = row.user_id.as_ref().map(|id| users.get(id).unwrap_or(id));
    let time = row.captured_at.format("%b %d, %H:%M:%S");
    rsx! {
        button { key: "{id}", r#type: "button", class: "capture-row", aria_pressed: current,
            title: "{id} · {absolute_time(row.captured_at)}", onclick: move |_| onselect.call(id.clone()),
            span { class: "capture-row-heading", strong { "{row.model}" } time { datetime: "{row.captured_at.to_rfc3339()}", "{time}" } }
            span { class: "capture-row-id",
                if turns { "Turn" }
                Id { value: row.request_id.clone(), head: 5, tail: 5, copy: false }
                span { class: if row.status >= 400 { "capture-status bad" } else { "capture-status" }, "HTTP {row.status}" }
                if row.archived { span { "Archived" } }
            }
            span { "{names.team(&row.team)} · {names.key(&row.key)}" if let Some(owner) = owner { " · {owner}" } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{current_start, is_newer_available, pop_newer, push_older};
    use bochi_ai_wire_request_captures::RequestCaptureCursorData;

    fn cursor(id: i64) -> RequestCaptureCursorData {
        RequestCaptureCursorData {
            captured_at: id * 1000,
            id,
        }
    }

    #[test]
    fn newer_returns_to_continued_results_page_after_scan_pauses() {
        // Page 1 pauses and Continue search finds results at cursor(14), with next cursor(15).
        let mut stack = vec![None];
        assert!(!is_newer_available(&stack));
        push_older(&mut stack, Some(cursor(14)), cursor(15));
        assert!(is_newer_available(&stack));
        assert_eq!(current_start(&stack), Some(cursor(15)));
        // Page 2 pauses and Continue search finds results at cursor(30), with next cursor(31).
        push_older(&mut stack, Some(cursor(30)), cursor(31));
        assert_eq!(current_start(&stack), Some(cursor(31)));
        // Newer returns straight to Page 2's results at cursor(30), then Page 1's at cursor(14).
        pop_newer(&mut stack);
        assert_eq!(current_start(&stack), Some(cursor(30)));
        assert!(is_newer_available(&stack));
        pop_newer(&mut stack);
        assert_eq!(current_start(&stack), Some(cursor(14)));
        assert!(!is_newer_available(&stack));
    }
}
