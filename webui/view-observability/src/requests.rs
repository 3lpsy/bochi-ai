use super::{
    date_range::custom_days,
    live::{LiveToggle, use_live},
    lookups,
    request_detail::RequestDrawer,
    request_header::RequestHeader,
    request_row::{RequestRow, columns},
    window::Window,
};
use bochi_ai_webui_format::count;
use bochi_ai_webui_kit_core::{EmptyState, Icon, IconName, now};
use bochi_ai_webui_kit_form::{DateRange, Segmented};
use bochi_ai_webui_kit_table::{
    DataTable, FilterBar, FilterSelect, Pager, SearchInput, use_query_state, use_search,
};
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_paths::{Page, Resource, param, with_param, with_query};
use bochi_ai_wire_usage::{RequestLogListParams, RequestOutcomeFilter};
use chrono::NaiveDate;
use dioxus::prelude::*;

const PAGE_SIZE: usize = 50;

/// `/requests`: the log with filters; `?request=<id>` opens a request's drawer, so Back closes it.
/// The older `/requests/<id>` form redirects to that.
#[component]
pub fn Requests(page: Page) -> Element {
    let route = router().full_route_string();
    match page.id() {
        Some(id) => {
            let to = with_query(&Resource::Requests.list(), &[("request", id)]);
            rsx! { Redirect { to } }
        }
        None if param(&route, "tab").as_deref() == Some("full") => {
            let to = with_param(
                &route.replacen("/requests?", "/requests/full?", 1),
                "tab",
                None,
            );
            rsx! { Redirect { to } }
        }
        None => rsx! { RequestLog {} },
    }
}

#[component]
fn Redirect(to: String) -> Element {
    use_effect(move || {
        navigator().replace(to.clone());
    });
    rsx! {}
}

#[component]
fn RequestLog() -> Element {
    let mut search = use_query_state("q", String::new());
    let mut page = use_query_state("page", 1_usize);
    let model = use_query_state("model", String::new());
    let key = use_query_state("key", String::new());
    let team = use_query_state("team", String::new());
    let account = use_query_state("account", String::new());
    let status = use_query_state("status", String::new());
    let mut window = use_signal(|| Window::from_route(&history().current_route()));
    use_effect(move || {
        let route = router().full_route_string();
        if route.split(['?', '#']).next() != Some("/requests") {
            return;
        }
        let from_url = Window::from_route(&route);
        if *window.peek() != from_url {
            window.set(from_url);
        }
    });
    let mut from = use_query_state("from", String::new());
    let mut to = use_query_state("to", String::new());
    let mut live = use_signal(|| false);
    let mut pushed = use_signal(|| false);
    let days = use_memo(move || custom_days(&from(), &to(), now().date_naive(), 7));
    let polling = use_memo(move || live() && window().is_relative() && page() == 1);
    // Reading the route subscribes to it, so Back and Forward open and close the drawer.
    let open = use_memo(|| param(&router().full_route_string(), "request"));
    let applied = use_search(search, page);
    let mut names_read = use_resource(lookups::names);
    let mut result = use_resource(move || {
        let (since, until) = window().bounds(now(), days());
        let params = RequestLogListParams {
            page: page(),
            page_size: PAGE_SIZE,
            search: applied(),
            team: Some(team()).filter(|v| !v.is_empty()),
            model: Some(model()).filter(|v| !v.is_empty()),
            key: Some(key()).filter(|v| !v.is_empty()),
            account: Some(account()).filter(|v| !v.is_empty()),
            outcome: match status().as_str() {
                "succeeded" => Some(RequestOutcomeFilter::Succeeded),
                "failed" => Some(RequestOutcomeFilter::Failed),
                _ => None,
            },
            since,
            until,
            ..Default::default()
        };
        async move { bochi_ai_webui_client_usage::request_logs(&params).await }
    });
    use_live(polling, result);
    let names = names_read.read().clone().unwrap_or_default();
    let (total, error, rows) = match &*result.read() {
        None => (0, None, None),
        Some(Err(e)) => (0, Some(e.to_string()), None),
        Some(Ok(list)) => (
            list.total,
            None,
            Some(
                list.items
                    .iter()
                    .cloned()
                    .map(|r| RequestRow::new(r, &names))
                    .collect::<Vec<_>>(),
            ),
        ),
    };
    let filtered = [search, model, key, team, account, status]
        .iter()
        .any(|s| !s.read().is_empty());
    let range = window().describe(days());
    let summary = rows
        .as_ref()
        .map(|_| format!("{}{range}", count(total as i64, "request", "requests")));
    let models = names.model_options();
    let empty = if filtered || window() != Window::All {
        rsx! { EmptyState { title: "No matching requests", body: "Widen the time range or clear a filter.", icon: IconName::Search } }
    } else {
        rsx! { EmptyState { title: "No requests yet", body: "Requests appear here once an app calls the gateway with a virtual key." } }
    };
    let today = now().date_naive();
    rsx! {
        RequestHeader {
            full: false,
            actions: rsx! {
                LiveToggle { on: polling(), disabled: !window().is_relative(), onchange: move |on| { if on { page.set(1); } live.set(on); } }
            },
        }
        div { class: "range-bar",
            Segmented {
                label: "Time range",
                value: window().as_str(),
                options: Window::choices(),
                onchange: move |v: String| {
                    let chosen = Window::parse(&v);
                    let next = chosen.apply_to_route(&with_param(&history().current_route(), "page", None));
                    page.set(1);
                    window.set(chosen);
                    navigator().replace(next);
                },
            }
            if window() == Window::Custom {
                DateRange {
                    start: days().0,
                    end: days().1,
                    today,
                    onchange: move |(s, e): (NaiveDate, NaiveDate)| {
                        page.set(1);
                        from.set(s.to_string());
                        to.set(e.to_string());
                    },
                }
            }
        }
        FilterBar { count: summary,
            SearchInput { label: "Search IDs, routes or models", value: search(), oninput: move |t| search.set(t) }
            FilterSelect { label: "Team", all: "All teams", value: team(), options: names.team_options(), onchange: move |v| apply_narrowing(page, team, "team", v, *window.peek()) }
            FilterSelect { label: "Model", all: "All models", value: model(), options: models, onchange: move |v| apply_narrowing(page, model, "model", v, *window.peek()) }
            FilterSelect { label: "Key", all: "All keys", value: key(), options: names.key_options(), onchange: move |v| apply_narrowing(page, key, "key", v, *window.peek()) }
            FilterSelect {
                label: "Status",
                all: "All statuses",
                value: status(),
                options: vec![("succeeded".into(), "Succeeded".into()), ("failed".into(), "Failed".into())],
                onchange: move |v| apply(page, status, v),
            }
            if !account.read().is_empty() {
                button { r#type: "button", class: "chip", aria_label: "Clear the account filter",
                    onclick: move |_| apply_narrowing(page, account, "account", String::new(), *window.peek()),
                    title: "{account}",
                    "Account {names.route(&account.read())} " Icon { name: IconName::Close }
                }
            }
        }
        LookupRetry { error: names.failure(), shown: true, onretry: move |_| names_read.restart() }
        DataTable {
            error,
            onretry: move |_| result.restart(),
            label: "Request logs",
            columns: columns(),
            rows,
            onopen: move |row: RequestRow| {
                let here = history().current_route();
                let next = window
                    .peek()
                    .apply_to_route(&with_param(&here, "request", Some(&row.id)));
                // A second row replaces the first, so one Back always returns to the list.
                if open.peek().is_some() {
                    navigator().replace(next);
                } else {
                    pushed.set(true);
                    navigator().push(next);
                }
            },
            empty,
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
        if let Some(id) = open() {
            RequestDrawer {
                key: "{id}",
                id,
                names: names.clone(),
                onclose: move |_| {
                    if pushed() {
                        pushed.set(false);
                        navigator().go_back();
                    } else {
                        let cleared = with_param(&history().current_route(), "request", None);
                        navigator().replace(window.peek().apply_to_route(&cleared));
                    }
                },
            }
        }
    }
}

fn apply(mut page: Signal<usize>, mut filter: Signal<String>, value: String) {
    page.set(1);
    filter.set(value);
}

fn apply_narrowing(
    mut page: Signal<usize>,
    mut filter: Signal<String>,
    param_name: &'static str,
    value: String,
    current_window: Window,
) {
    let without_page = with_param(&history().current_route(), "page", None);
    let updated = with_param(
        &without_page,
        param_name,
        (!value.is_empty()).then_some(value.as_str()),
    );
    let next = current_window.apply_to_route(&updated);
    page.set(1);
    filter.set(value);
    navigator().replace(next);
}
