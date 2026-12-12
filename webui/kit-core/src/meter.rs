use bochi_ai_webui_format::money;
use dioxus::prelude::*;

/// Share of `limit` used, 0 to 100, or `None` without a positive limit.
pub fn share(used: i64, limit: Option<i64>) -> Option<f64> {
    limit
        .filter(|cap| *cap > 0)
        .map(|cap| (used as f64 / cap as f64 * 100.0).clamp(0.0, 100.0))
}

/// The meter class for a share: amber from 75%, red from 90%.
pub fn meter_class(share: f64) -> &'static str {
    if share >= 90.0 {
        "meter bad"
    } else if share >= 75.0 {
        "meter warn"
    } else {
        "meter"
    }
}

/// Spend against a cap in a table cell: "$1.50 / $5.00" over a bar. Without a cap the line
/// reads "$1.50 / No limit" alone; an empty track would read as 0% used.
#[component]
pub fn SpendMeter(used: i64, limit: Option<i64>) -> Element {
    let Some(p) = share(used, limit) else {
        return rsx! {
            div { class: "spend",
                span { "{money(used)}" span { class: "muted", " / No limit" } }
            }
        };
    };
    let cap = limit.map(money).unwrap_or_default();
    rsx! {
        div { class: "spend", title: "{p:.0}% used",
            span { "{money(used)}" span { class: "muted", " / {cap}" } }
            div { class: meter_class(p), role: "meter", aria_valuenow: "{p:.0}", aria_valuemin: "0", aria_valuemax: "100",
                i { style: "width:{p:.1}%" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shares_clamp_and_skip_missing_caps() {
        assert_eq!(super::share(50, Some(200)), Some(25.0));
        assert_eq!(super::share(500, Some(200)), Some(100.0));
        assert_eq!(super::share(5, Some(0)), None);
        assert_eq!(super::share(5, None), None);
        assert_eq!(super::meter_class(80.0), "meter warn");
    }
}
