use super::summary::Leader;
use bochi_ai_webui_format::{PLAN_NOTE, charge, number};
use bochi_ai_webui_kit_core::{EmptyState, IconName, Skeleton};
use dioxus::prelude::*;

/// A ranked list (top models or keys this month) with a share bar beside each name.
#[component]
pub(crate) fn Leaders(
    title: String,
    /// The first column's heading, such as "Model".
    noun: String,
    more: String,
    rows: Option<Vec<Leader>>,
    /// Display name and detail link for an entry, such as a key's alias and `/keys/<id>`.
    label: Callback<String, (String, Option<String>)>,
) -> Element {
    let (by_spend, peak) = rows.as_deref().map_or((false, 1), leader_scale);
    rsx! {
        section { class: "panel leaders",
            header { class: "panel-head",
                h2 { "{title}" }
                Link { to: more, "View usage" }
            }
            match rows {
                None => rsx! {
                    for i in 0..4 { div { key: "{i}", class: "leader", Skeleton {} } }
                },
                Some(rows) if rows.is_empty() => rsx! {
                    EmptyState { title: "No traffic this month", body: "Requests show here once apps call the gateway.", icon: IconName::Info }
                },
                Some(rows) => rsx! {
                    ol { class: "leader-list",
                        li { class: "leader leader-head", aria_hidden: "true",
                            span { "{noun}" }
                            span { class: "end", "Requests" }
                            span { class: "end", "Cost" }
                        }
                        for row in rows {
                            {
                                let (name, to) = label.call(row.name.clone());
                                let size = if by_spend { row.spend_micros } else { row.requests };
                                let width = size as f64 * 100.0 / peak as f64;
                                rsx! {
                                    li { key: "{row.name}", class: "leader",
                                        div { class: "leader-name",
                                            match to {
                                                Some(to) => rsx! { Link { class: "row-title", to, title: "{row.name}", "{name}" } },
                                                None => rsx! { code { title: "{row.name}", "{name}" } },
                                            }
                                            span { class: "leader-bar", i { style: "width:{width:.1}%" } }
                                        }
                                        span { class: "end", {number(row.requests)} }
                                        span { class: "end", title: if row.plan_requests > 0 { PLAN_NOTE },
                                            {charge(row.spend_micros, row.plan_requests > 0)}
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// Active bar metric (`by_spend`) and its peak value, strictly from the active metric.
fn leader_scale(rows: &[Leader]) -> (bool, i64) {
    let by_spend = rows.iter().any(|r| r.spend_micros > 0);
    let peak = rows
        .iter()
        .map(|r| if by_spend { r.spend_micros } else { r.requests })
        .max()
        .unwrap_or(1)
        .max(1);
    (by_spend, peak)
}

#[cfg(test)]
mod tests {
    use super::{Leader, leader_scale};

    #[test]
    fn peak_comes_strictly_from_the_active_metric() {
        let rows = [
            Leader {
                name: "metered".into(),
                requests: 10,
                spend_micros: 500,
                plan_requests: 0,
            },
            Leader {
                name: "plan".into(),
                requests: 10_000,
                spend_micros: 0,
                plan_requests: 10_000,
            },
        ];
        assert_eq!(leader_scale(&rows), (true, 500));
        assert_eq!(leader_scale(&rows[1..]), (false, 10_000));
    }
}
