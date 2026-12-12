use super::calendar::{first_of_month, is_allowed, label, month_grid, shift_month};
use bochi_ai_webui_kit_core::{Icon, IconName};
use chrono::{Datelike, NaiveDate};
use dioxus::prelude::*;

/// A field-height button that opens a month calendar; it replaces the browser's date input.
/// `today` anchors the first month shown when there is no value and marks today in the grid.
#[component]
pub fn DatePicker(
    id: String,
    value: Option<NaiveDate>,
    today: NaiveDate,
    onchange: EventHandler<NaiveDate>,
    min: Option<NaiveDate>,
    max: Option<NaiveDate>,
    /// Names the button when no `Field` label points at it, such as "From".
    label_text: Option<String>,
    #[props(default = "Pick a date".to_string())] placeholder: String,
    #[props(default)] invalid: bool,
) -> Element {
    let mut open = use_signal(|| false);
    let mut month = use_signal(|| first_of_month(value.unwrap_or(today)));
    let shown = value.map_or_else(|| placeholder.clone(), label);
    let mut pick = move |day: NaiveDate| {
        open.set(false);
        onchange.call(day);
    };
    let can_back = min.is_none_or(|m| shift_month(month(), -1) >= first_of_month(m));
    let can_forward = max.is_none_or(|m| shift_month(month(), 1) <= m);
    rsx! {
        div {
            class: "date-picker",
            onkeydown: move |event| {
                if open() && event.key() == Key::Escape {
                    event.prevent_default();
                    event.stop_propagation();
                    open.set(false);
                }
            },
            button {
                id: "{id}",
                class: if value.is_some() { "control date-trigger" } else { "control date-trigger empty" },
                r#type: "button",
                aria_haspopup: "dialog",
                aria_expanded: "{open}",
                aria_invalid: "{invalid}",
                aria_label: label_text.map(|text| format!("{text}: {shown}")),
                aria_describedby: "{id}-help {id}-error",
                onclick: move |_| {
                    month.set(first_of_month(value.unwrap_or(today)));
                    open.toggle();
                },
                span { "{shown}" }
                Icon { name: IconName::Calendar }
            }
            if open() {
                div { class: "menu-scrim", onclick: move |_| open.set(false) }
                div { class: "calendar", role: "dialog", aria_label: "Choose a date",
                    div { class: "calendar-head",
                        button { class: "icon-button", r#type: "button", aria_label: "Previous month", disabled: !can_back,
                            onclick: move |_| month.set(shift_month(month(), -1)), Icon { name: IconName::ChevronLeft } }
                        strong { "{month().format(\"%B %Y\")}" }
                        button { class: "icon-button", r#type: "button", aria_label: "Next month", disabled: !can_forward,
                            onclick: move |_| month.set(shift_month(month(), 1)), Icon { name: IconName::ChevronRight } }
                    }
                    div { class: "calendar-grid", role: "grid",
                        for weekday in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                            span { class: "calendar-weekday", "{weekday}" }
                        }
                        for day in month_grid(month()) {
                            button {
                                key: "{day}",
                                r#type: "button",
                                class: day_class(day, month(), value, today),
                                disabled: !is_allowed(day, min, max),
                                aria_label: label(day),
                                aria_pressed: "{value == Some(day)}",
                                onclick: move |_| pick(day),
                                "{day.day()}"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn day_class(
    day: NaiveDate,
    month: NaiveDate,
    value: Option<NaiveDate>,
    today: NaiveDate,
) -> String {
    let mut class = String::from("calendar-day");
    if day.month() != month.month() {
        class.push_str(" outside");
    }
    if day == today {
        class.push_str(" today");
    }
    if value == Some(day) {
        class.push_str(" selected");
    }
    class
}
