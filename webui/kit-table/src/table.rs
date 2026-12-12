use super::{Column, Direction, Sort, TableRow};
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton};
use dioxus::prelude::*;

/// A list table: sortable headers, clickable rows, an actions column, skeleton rows and an empty state.
/// `rows` is `None` while loading. A load `error` replaces the rows, so it never shows beside the
/// empty state. `onopen` fires for a click anywhere on a row outside its actions.
#[component]
pub fn DataTable<T: TableRow>(
    label: String,
    columns: Vec<Column<T>>,
    rows: Option<Vec<T>>,
    onopen: Option<EventHandler<T>>,
    actions: Option<Callback<T, Element>>,
    empty: Element,
    /// Why the rows failed to load; `onretry` reloads them.
    error: Option<String>,
    onretry: Option<EventHandler<()>>,
) -> Element {
    let mut sort = use_signal(|| None::<Sort>);
    let span = columns.len() + usize::from(actions.is_some());
    let failed = error.is_some();
    let mut ordered = if failed {
        Vec::new()
    } else {
        rows.clone().unwrap_or_default()
    };
    if let Some(current) = sort()
        && let Some(order) = columns
            .iter()
            .find(|column| column.key == current.key)
            .and_then(|column| column.order)
    {
        ordered.sort_by(order);
        if current.direction == Direction::Descending {
            ordered.reverse();
        }
    }
    rsx! {
        div { class: "table-wrap",
            table { class: "data-table", aria_label: "{label}", aria_busy: "{rows.is_none() && !failed}",
                thead {
                    tr {
                        for column in columns.iter().copied() {
                            th {
                                key: "{column.key}",
                                scope: "col",
                                class: column.class(),
                                aria_sort: match sort() {
                                    Some(s) if s.key == column.key && s.direction == Direction::Ascending => "ascending",
                                    Some(s) if s.key == column.key => "descending",
                                    _ => "none",
                                },
                                if column.order.is_some() {
                                    button {
                                        class: "sort",
                                        r#type: "button",
                                        onclick: move |_| sort.set(Some(Sort::toggled(sort(), column.key))),
                                        "{column.label}"
                                        Icon {
                                            size: 12,
                                            name: match sort() {
                                                Some(s) if s.key == column.key && s.direction == Direction::Ascending => IconName::SortUp,
                                                Some(s) if s.key == column.key => IconName::SortDown,
                                                _ => IconName::Sort,
                                            },
                                        }
                                    }
                                } else {
                                    "{column.label}"
                                }
                            }
                        }
                        if actions.is_some() {
                            th { class: "actions-col", span { class: "visually-hidden", "Actions" } }
                        }
                    }
                }
                tbody {
                    if let Some(message) = error {
                        tr { class: "empty-row",
                            td { colspan: "{span}",
                                ErrorState {
                                    message,
                                    onretry: move |_| {
                                        if let Some(retry) = onretry {
                                            retry.call(());
                                        }
                                    },
                                }
                            }
                        }
                    } else if rows.is_none() {
                        for index in 0..5 {
                            tr { key: "skeleton-{index}", class: "skeleton-row",
                                for column in columns.iter() {
                                    td { key: "{column.key}", class: column.class(), Skeleton { width: if index % 2 == 0 { "70%" } else { "45%" } } }
                                }
                                if actions.is_some() { td { class: "actions-col" } }
                            }
                        }
                    } else if ordered.is_empty() {
                        tr { class: "empty-row",
                            td { colspan: "{span}", {empty} }
                        }
                    }
                    for row in ordered {
                        tr {
                            key: "{row.key()}",
                            class: if onopen.is_some() { "clickable" } else { "" },
                            onclick: {
                                let row = row.clone();
                                move |_| {
                                    if let Some(open) = onopen {
                                        open.call(row.clone());
                                    }
                                }
                            },
                            for column in columns.iter() {
                                td {
                                    key: "{column.key}",
                                    class: column.class(),
                                    {(column.cell)(&row)}
                                }
                            }
                            if let Some(render) = actions {
                                td {
                                    class: "actions-col",
                                    onclick: move |event| event.stop_propagation(),
                                    {render.call(row.clone())}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
