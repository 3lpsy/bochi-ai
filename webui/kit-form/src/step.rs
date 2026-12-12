use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// A typed decimal that is not a number or lies outside the allowed range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange;

/// Reads a decimal within `min..=max`. Blank is `None`, the field's default.
pub fn parse_decimal(text: &str, min: f64, max: f64) -> Result<Option<f64>, OutOfRange> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .ok()
        .filter(|value| (min..=max).contains(value))
        .map(Some)
        .ok_or(OutOfRange)
}

/// The value one step up or down, kept within the range. Blank or unreadable text starts at `min`.
pub fn stepped(text: &str, step: f64, min: f64, max: f64, up: bool) -> String {
    let next = match text.trim().parse::<f64>().ok().filter(|v| v.is_finite()) {
        Some(current) => (current + if up { step } else { -step }).clamp(min, max),
        None => min,
    };
    // Rounding to the step's decimals keeps 0.7 + 0.1 from showing as 0.7999.
    let decimals = step.to_string().split_once('.').map_or(0, |(_, d)| d.len());
    let shown = format!("{next:.decimals$}");
    if shown.contains('.') {
        shown.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        shown
    }
}

/// A decimal with minus and plus buttons, such as a temperature from 0 to 2. Arrow keys move it
/// one `step` too. The text is kept as typed; read it with `parse_decimal`.
#[component]
pub fn StepInput(
    id: String,
    value: String,
    oninput: EventHandler<String>,
    min: f64,
    max: f64,
    step: f64,
    placeholder: Option<String>,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
) -> Element {
    let current = parse_decimal(&value, min, max).ok().flatten();
    let nudge = {
        let value = value.clone();
        move |up: bool| oninput.call(stepped(&value, step, min, max, up))
    };
    let (by_key, down, up) = (nudge.clone(), nudge.clone(), nudge);
    rsx! {
        div { class: "adorned narrow stepper",
            input {
                id: "{id}",
                class: "control",
                r#type: "text",
                role: "spinbutton",
                inputmode: "decimal",
                autocomplete: "off",
                maxlength: 8,
                value: "{value}",
                placeholder: placeholder.unwrap_or_default(),
                disabled,
                aria_invalid: "{invalid}",
                aria_valuemin: "{min}",
                aria_valuemax: "{max}",
                aria_valuenow: current.map(|v| v.to_string()),
                aria_describedby: "{id}-help {id}-error",
                oninput: move |event| oninput.call(event.value()),
                onkeydown: move |event: KeyboardEvent| match event.key() {
                    Key::ArrowUp => { event.prevent_default(); by_key(true); }
                    Key::ArrowDown => { event.prevent_default(); by_key(false); }
                    _ => {}
                },
            }
            // The arrow keys already step, so the buttons stay out of the tab order.
            button { class: "step", r#type: "button", tabindex: "-1", aria_label: "Decrease", disabled: disabled || current.is_some_and(|v| v <= min),
                onclick: move |_| down(false), Icon { name: IconName::Minus, size: 14 } }
            button { class: "step", r#type: "button", tabindex: "-1", aria_label: "Increase", disabled: disabled || current.is_some_and(|v| v >= max),
                onclick: move |_| up(true), Icon { name: IconName::Plus, size: 14 } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OutOfRange, parse_decimal, stepped};

    #[test]
    fn decimals_stay_in_range_and_blank_is_the_default() {
        assert_eq!(parse_decimal("", 0.0, 2.0), Ok(None));
        assert_eq!(parse_decimal(" 0.7 ", 0.0, 2.0), Ok(Some(0.7)));
        assert_eq!(parse_decimal("2", 0.0, 2.0), Ok(Some(2.0)));
        for bad in ["2.1", "-1", "hot", "NaN", "inf"] {
            assert_eq!(parse_decimal(bad, 0.0, 2.0), Err(OutOfRange), "{bad}");
        }
    }

    #[test]
    fn steps_round_to_the_step_and_stop_at_the_bounds() {
        assert_eq!(stepped("0.7", 0.1, 0.0, 2.0, true), "0.8");
        assert_eq!(stepped("1.1", 0.1, 0.0, 2.0, false), "1");
        assert_eq!(stepped("2", 0.1, 0.0, 2.0, true), "2");
        assert_eq!(stepped("0", 0.1, 0.0, 2.0, false), "0");
        assert_eq!(stepped("", 0.1, 0.0, 2.0, true), "0");
        assert_eq!(stepped("hot", 0.1, 0.0, 2.0, false), "0");
        assert_eq!(stepped("7", 0.1, 0.0, 2.0, false), "2");
        assert_eq!(stepped("3", 1.0, 1.0, 10.0, true), "4");
    }
}
