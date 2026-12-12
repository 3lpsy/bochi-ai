use super::DatePicker;
use chrono::NaiveDate;
use dioxus::prelude::*;

/// Two kit date pickers for a span of whole days. The end never falls before the start or after `today`.
#[component]
pub fn DateRange(
    start: NaiveDate,
    end: NaiveDate,
    today: NaiveDate,
    onchange: EventHandler<(NaiveDate, NaiveDate)>,
) -> Element {
    rsx! {
        div { class: "date-range", role: "group", aria_label: "Custom range",
            DatePicker { id: "range-from", label_text: "From", value: Some(start), today, max: Some(today),
                onchange: move |day: NaiveDate| onchange.call((day, end.max(day))) }
            span { class: "muted", "to" }
            DatePicker { id: "range-to", label_text: "To", value: Some(end), today, min: Some(start), max: Some(today),
                onchange: move |day: NaiveDate| onchange.call((start.min(day), day)) }
        }
    }
}
