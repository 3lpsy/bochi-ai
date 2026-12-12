use dioxus::prelude::*;

/// Reads a USD amount typed as dollars. Blank is `None`; more than six decimals or a sign is an error.
pub fn parse_money(text: &str) -> Result<Option<i64>, &'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let body = trimmed
        .strip_prefix('$')
        .unwrap_or(trimmed)
        .trim()
        .replace(',', "");
    bochi_ai_webui_format::parse_usd_micros(&body)
        .map(Some)
        .ok_or("Enter a dollar amount such as 25 or 12.50.")
}

/// A dollar amount with a `$` adornment. Pair it with `parse_money`.
#[component]
pub fn MoneyInput(
    id: String,
    value: String,
    oninput: EventHandler<String>,
    placeholder: Option<String>,
    #[props(default)] invalid: bool,
    /// Text after the amount, such as "/ month".
    suffix: Option<String>,
) -> Element {
    rsx! {
        div { class: "adorned",
            span { class: "adornment", "$" }
            input {
                id: "{id}",
                class: "control",
                r#type: "text",
                inputmode: "decimal",
                autocomplete: "off",
                value: "{value}",
                placeholder: placeholder.unwrap_or_default(),
                aria_invalid: "{invalid}",
                aria_describedby: "{id}-help {id}-error",
                oninput: move |event| oninput.call(event.value()),
            }
            if let Some(suffix) = suffix {
                span { class: "adornment end", "{suffix}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_money;

    #[test]
    fn dollars_become_micros_and_bad_input_is_rejected() {
        assert_eq!(parse_money(""), Ok(None));
        assert_eq!(parse_money("   "), Ok(None));
        assert_eq!(parse_money("$ 25"), Ok(Some(25_000_000)));
        assert_eq!(parse_money(" $1,250.5 "), Ok(Some(1_250_500_000)));
        for bad in ["$", ",", "$,", "$$$", "$$25", "-3", "12.1234567"] {
            assert!(parse_money(bad).is_err(), "{bad}");
        }
    }
}
