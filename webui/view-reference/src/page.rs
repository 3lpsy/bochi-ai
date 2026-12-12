use super::catalog::{FAMILIES, Filter, METHODS, Operation, operations, select};
use super::detail::OperationDrawer;
use bochi_ai_webui_kit_core::{Disclosure, EmptyState, IconName, PageHeader};
use bochi_ai_webui_kit_table::{
    Column, DataTable, FilterBar, FilterSelect, Pager, SearchInput, TableRow, use_query_state,
    use_search,
};
use dioxus::prelude::*;
use std::rc::Rc;

const PAGE_SIZE: usize = 25;

#[derive(Clone, Copy)]
struct OpenOperation(Callback<Operation>);

/// `/reference`: every gateway operation with search, API, resource and method filters.
#[component]
pub fn Reference() -> Element {
    let all = use_hook(|| Rc::new(operations()));
    let mut search = use_query_state("q", String::new());
    let mut page = use_query_state("page", 1_usize);
    let mut family = use_query_state("api", String::new());
    let mut resource = use_query_state("resource", String::new());
    let mut method = use_query_state("method", String::new());
    let mut opened_from_list = use_signal(|| false);
    let lookup_all = all.clone();
    let open = use_memo(move || {
        let route = router().full_route_string();
        bochi_ai_webui_paths::param(&route, "operation")
            .and_then(|id| lookup_all.iter().find(|op| op.key() == id).cloned())
    });
    let open_op = use_callback(move |op: Operation| {
        let here = history().current_route();
        let next = operation_route(&here, &op);
        // Switching while a drawer is open replaces it, so one Back always returns to the list.
        if open.peek().is_some() {
            navigator().replace(next);
        } else {
            opened_from_list.set(true);
            navigator().push(next);
        }
    });
    use_context_provider(|| OpenOperation(open_op));
    let applied = use_search(search, page);
    let filter = Filter {
        text: applied(),
        family: family(),
        resource: resource(),
        method: method(),
    };
    let (rows, resources) = select(&all, &filter);
    let total = rows.len();
    let current = clamped_page(page(), total, PAGE_SIZE);
    let shown = rows
        .into_iter()
        .skip((current - 1) * PAGE_SIZE)
        .take(PAGE_SIZE)
        .collect::<Vec<_>>();
    let count = Some(match total {
        1 => "1 operation".to_string(),
        n => format!("{n} operations"),
    });
    let pair = |name: &str| (name.to_string(), name.to_string());
    rsx! {
        PageHeader {
            title: "API reference",
            subtitle: "Every operation the gateway serves, by API family.",
            actions: rsx! { Link { class: "button", to: "/playground", "Open playground" } },
        }
        FilterBar { count,
            SearchInput { label: "Search paths or operations", value: search(), oninput: move |t| search.set(t) }
            FilterSelect { label: "API", all: "All APIs", value: family(),
                options: FAMILIES.iter().map(|(name, _)| pair(name)).collect::<Vec<_>>(),
                onchange: move |v| { family.set(v); resource.set(String::new()); page.set(1); } }
            FilterSelect { label: "Resource", all: "All resources", value: resource(),
                options: resources.iter().map(|name| pair(name)).collect::<Vec<_>>(),
                onchange: move |v| { resource.set(v); page.set(1); } }
            FilterSelect { label: "Method", all: "All methods", value: method(),
                options: METHODS.iter().map(|name| pair(name)).collect::<Vec<_>>(),
                onchange: move |v| { method.set(v); page.set(1); } }
        }
        DataTable {
            label: "Operations",
            columns: columns(),
            rows: Some(shown),
            onopen: move |op: Operation| open_op.call(op),
            empty: rsx! { EmptyState { title: "No matching operations", body: "Change the search or filters.", icon: IconName::Search } },
        }
        Pager { page: current, page_size: PAGE_SIZE, total: total as u64, onpage: move |n| page.set(n) }
        Disclosure { title: "Catalog sources", class: "advanced reference-notes",
            p {
                a { href: "https://github.com/openai/openai-openapi/blob/11c1e5d921f658e4f2b31e769b01cf043df9cf57/openapi.yaml", "OpenAI API catalog v2.3.0" }
                ". Bochi operations follow the gateway router; compatibility adapters accept "
                a { href: "https://github.com/BerriAI/litellm/tree/acce1a113d2a36fa191446b468dbaa8de5187bc7/litellm/proxy/management_endpoints", "LiteLLM v1.112.1 management requests" }
                "."
            }
        }
        Disclosure { title: "Credentials and resource ownership", class: "advanced reference-notes",
            p { "Model requests take a gateway virtual key as a bearer credential. Routes without a request-body model can select an alias with x-bochi-model." }
            p { "Responses stored with store: true belong to the originating team, key and model. Provider-managed files, background jobs and other remote resources require a dedicated provider project for that team. Organization routes require operator access. Available operations depend on the upstream provider." }
        }
        if let Some(op) = open() {
            OperationDrawer {
                op,
                onclose: move |_| {
                    if *opened_from_list.peek() {
                        opened_from_list.set(false);
                        navigator().go_back();
                    } else {
                        navigator().replace(close_operation_route(&history().current_route()));
                    }
                },
            }
        }
    }
}

fn operation_route(route: &str, op: &Operation) -> String {
    bochi_ai_webui_paths::with_param(route, "operation", Some(&op.key()))
}

fn close_operation_route(route: &str) -> String {
    bochi_ai_webui_paths::with_param(route, "operation", None)
}

fn columns() -> Vec<Column<Operation>> {
    vec![
        Column::new(
            "method",
            "Method",
            |op: &Operation| rsx! { span { class: "chip mono method", "{op.method}" } },
        ),
        Column::new("path", "Path", |op: &Operation| {
            let target = op.clone();
            let open_op = try_consume_context::<OpenOperation>();
            rsx! {
                Link {
                    class: "row-title mono-cell",
                    to: operation_route(&history().current_route(), op),
                    onclick_only: true,
                    onclick: move |event: MouseEvent| {
                        event.stop_propagation();
                        if let Some(open_op) = open_op {
                            open_op.0.call(target.clone());
                        }
                    },
                    "{op.path}"
                }
            }
        }),
        Column::new(
            "operation",
            "Operation",
            |op: &Operation| rsx! { "{op.label}" },
        ),
        Column::new(
            "api",
            "API",
            |op: &Operation| rsx! { span { class: "muted", "{op.family}" } },
        ),
    ]
}

fn clamped_page(page: usize, total: usize, page_size: usize) -> usize {
    let pages = total.div_ceil(page_size.max(1)).max(1);
    page.clamp(1, pages)
}

#[cfg(test)]
mod tests {
    use super::{clamped_page, close_operation_route};

    #[test]
    fn page_is_clamped_to_valid_range() {
        assert_eq!(clamped_page(0, 50, 25), 1);
        assert_eq!(clamped_page(1, 50, 25), 1);
        assert_eq!(clamped_page(2, 50, 25), 2);
        assert_eq!(clamped_page(99, 50, 25), 2);
        assert_eq!(clamped_page(5, 0, 25), 1);
    }

    #[test]
    fn closing_operation_removes_only_operation_param() {
        assert_eq!(
            close_operation_route("/reference?operation=chat.create"),
            "/reference"
        );
        assert_eq!(
            close_operation_route("/reference?api=OpenAI&operation=chat.create"),
            "/reference?api=OpenAI"
        );
    }
}
