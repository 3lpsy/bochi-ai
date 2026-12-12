use super::{Unit, nice_ticks};
use dioxus::prelude::*;

/// One bar: `value` at the bottom and an optional `secondary` stacked above it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// The x-axis label, such as "Dec 4" or "14:20".
    pub label: String,
    pub value: i64,
    pub secondary: i64,
}

/// A bar chart with y gridlines and tick labels and x labels at the ends and middle.
/// `series` names the two stacked parts, such as succeeded and failed, and shows a legend: the
/// first is drawn neutral and the second in the failure colour. Without it bars are one colour.
#[component]
pub fn BarChart(
    label: String,
    bars: Vec<Bar>,
    #[props(default)] unit: Unit,
    series: Option<(String, String)>,
) -> Element {
    let peak = bars
        .iter()
        .map(|b| b.value + b.secondary)
        .max()
        .unwrap_or(0);
    let ticks = nice_ticks(peak);
    let top = (*ticks.last().unwrap_or(&1)).max(1) as f64;
    let pct = move |v: i64| v as f64 * 100.0 / top;
    let last = bars.len().saturating_sub(1);
    let shown = |i: usize| i == 0 || i == last || i == last / 2;
    let mut hovered = use_signal(|| None::<usize>);
    let tip = hovered().and_then(|i| bars.get(i).map(|bar| (i, bar)));
    let count = bars.len().max(1) as f64;
    rsx! {
        figure { class: if series.is_some() { "bar-chart stacked" } else { "bar-chart" }, role: "img", aria_label: "{label}",
            if let Some((first, second)) = &series {
                figcaption { class: "chart-legend",
                    span { i { class: "swatch primary" } "{first}" }
                    span { i { class: "swatch secondary" } "{second}" }
                }
            }
            div { class: "chart-body",
                div { class: "chart-y", aria_hidden: "true",
                    for tick in ticks.iter().copied() {
                        span { key: "{tick}", style: "bottom:{pct(tick):.2}%", "{unit.format(tick)}" }
                    }
                }
                div { class: "chart-plot",
                    for tick in ticks.iter().copied() {
                        div { key: "g{tick}", class: "chart-grid", style: "bottom:{pct(tick):.2}%" }
                    }
                    div { class: "chart-bars",
                        for (i, bar) in bars.iter().enumerate() {
                            div {
                                key: "{i}",
                                class: "chart-bar",
                                onmouseenter: move |_| hovered.set(Some(i)),
                                onmouseleave: move |_| hovered.set(None),
                                div { class: "secondary", style: "height:{pct(bar.secondary):.2}%" }
                                div { class: "primary", style: "height:{pct(bar.value):.2}%" }
                            }
                        }
                    }
                    if let Some((i, bar)) = tip {
                        div {
                            class: tip_class(i, bars.len()),
                            style: "left:{(i as f64 + 0.5) * 100.0 / count:.2}%",
                            aria_hidden: "true",
                            strong { "{bar.label}" }
                            for (name, value) in tip_lines(bar, unit, series.as_ref()) {
                                span { key: "{name}", "{name}" b { "{value}" } }
                            }
                        }
                    }
                }
            }
            div { class: "chart-x", aria_hidden: "true",
                for (i, bar) in bars.iter().enumerate() {
                    span { key: "{i}", if shown(i) { "{bar.label}" } }
                }
            }
        }
    }
}

/// The tooltip's rows: each series and the total for a stacked bar, else the value alone.
fn tip_lines(bar: &Bar, unit: Unit, series: Option<&(String, String)>) -> Vec<(String, String)> {
    match series {
        Some((first, second)) => vec![
            (first.clone(), unit.exact(bar.value)),
            (second.clone(), unit.exact(bar.secondary)),
            ("Total".into(), unit.exact(bar.value + bar.secondary)),
        ],
        None => vec![(String::new(), unit.exact(bar.value + bar.secondary))],
    }
}

/// Near either edge the tooltip anchors to that side, so it never leaves the plot.
fn tip_class(index: usize, len: usize) -> &'static str {
    if index * 5 < len {
        "chart-tip start"
    } else if (index + 1) * 5 > len * 4 {
        "chart-tip end"
    } else {
        "chart-tip"
    }
}

#[cfg(test)]
mod tests {
    use super::{Bar, tip_class, tip_lines};
    use crate::Unit;

    #[test]
    fn the_tooltip_names_each_series_and_the_total() {
        let bar = Bar {
            label: "14:00".into(),
            value: 1200,
            secondary: 3,
        };
        let series = ("Succeeded".to_string(), "Failed".to_string());
        let lines = tip_lines(&bar, Unit::Count, Some(&series));
        assert_eq!(lines[0], ("Succeeded".into(), "1,200".into()));
        assert_eq!(lines[2], ("Total".into(), "1,203".into()));
        assert_eq!(tip_lines(&bar, Unit::Count, None).len(), 1);
        assert_eq!(tip_class(0, 24), "chart-tip start");
        assert_eq!(tip_class(12, 24), "chart-tip");
        assert_eq!(tip_class(23, 24), "chart-tip end");
    }
}
