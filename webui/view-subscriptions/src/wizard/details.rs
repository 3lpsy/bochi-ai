use super::candidates::{Candidate, Prices};
use bochi_ai_webui_kit_form::{Field, MoneyInput, NumberInput, parse_count, parse_money};
use bochi_ai_webui_kit_overlay::Drawer;
use dioxus::prelude::*;

/// What the drawer adds to a listed model no preset describes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Details {
    pub limits: (u32, u32),
    pub prices: Option<Prices>,
}

struct Typed {
    input_tokens: String,
    output_tokens: String,
    input_price: String,
    output_price: String,
    cached_price: String,
}

fn usd_text(micros: i64) -> String {
    let text = bochi_ai_webui_format::usd_from_micros(micros);
    match text.split_once('.') {
        None => format!("{text}.00"),
        Some((_, cents)) if cents.len() == 1 => format!("{text}0"),
        Some(_) => text,
    }
}

impl Typed {
    fn from_candidate(candidate: &Candidate) -> Self {
        let prices = candidate.prices;
        Self {
            input_tokens: candidate
                .limits
                .map(|l| l.0.to_string())
                .unwrap_or_default(),
            output_tokens: candidate
                .limits
                .map(|l| l.1.to_string())
                .unwrap_or_default(),
            input_price: prices.map(|p| usd_text(p.input)).unwrap_or_default(),
            output_price: prices.map(|p| usd_text(p.output)).unwrap_or_default(),
            cached_price: prices
                .and_then(|p| p.cached)
                .map(usd_text)
                .unwrap_or_default(),
        }
    }
}

// Each problem on its own field: (context, output, input price, output price, cached price).
type Problems = [Option<&'static str>; 5];

fn check(t: &Typed, needs_price: bool) -> Result<Details, Problems> {
    let mut problems: Problems = [None; 5];
    let count = |text: &str, max: u64| parse_count(text).filter(|n| (1..=max).contains(n));
    let input = count(&t.input_tokens, 10_000_000);
    let output = count(&t.output_tokens, 1_000_000);
    if input.is_none() {
        problems[0] = Some("Enter a context window from 1 to 10,000,000 tokens.");
    }
    match (input, output) {
        (_, None) => problems[1] = Some("Enter a cap from 1 to 1,000,000 tokens."),
        (Some(i), Some(o)) if o > i => {
            problems[1] = Some("The output cap cannot exceed the context window.");
        }
        _ => {}
    }
    let mut price = |at: usize, text: &str| match parse_money(text) {
        Ok(v) => v,
        Err(message) => {
            problems[at] = Some(message);
            None
        }
    };
    let prices = Prices {
        input: price(2, &t.input_price).unwrap_or(0),
        output: price(3, &t.output_price).unwrap_or(0),
        // Blank stays unset, which bills cached tokens at the input rate.
        cached: price(4, &t.cached_price),
        ..Prices::default()
    };
    // The gateway refuses the same pair, since reservations price every prompt token as input.
    if prices.cached.is_some_and(|c| c > prices.input) && problems[4].is_none() {
        problems[4] = Some("Cached input cannot cost more than input.");
    }
    if needs_price && !prices.is_set() && problems[2].is_none() {
        problems[2] = Some("The pool's fallback bills this model, so enter its prices.");
    }
    match (input, output, problems.iter().all(Option::is_none)) {
        (Some(i), Some(o), true) => Ok(Details {
            limits: (i as u32, o as u32),
            prices: prices.is_set().then_some(prices),
        }),
        _ => Err(problems),
    }
}

/// Limits, and prices where a fallback may bill, for a model the provider lists bare.
#[component]
pub(super) fn DetailsDrawer(
    candidate: Candidate,
    needs_price: bool,
    onclose: EventHandler<()>,
    onsave: EventHandler<Details>,
) -> Element {
    let mut typed = use_signal(|| Typed::from_candidate(&candidate));
    let mut problems = use_signal(|| [None::<&'static str>; 5]);
    let shown = |at: usize| problems.read()[at].map(str::to_owned);
    let save = move |_| match check(&typed.read(), needs_price) {
        Ok(details) => {
            onsave.call(details);
            onclose.call(());
        }
        Err(found) => problems.set(found),
    };
    let price_help = if needs_price {
        "Required: this pool falls back to a metered provider, which bills at these prices."
    } else {
        "Covered by the plan. Needed before this pool gets a fallback."
    };
    // Titled after the row's button: a listed model with known limits only lacks prices.
    let pricing = candidate.limits.is_some();
    let title = if pricing { "Set prices" } else { "Set limits" };
    rsx! {
        Drawer { title: "{title} for {candidate.name}", onclose: move |_| onclose.call(()),
            if pricing {
                p { class: "muted", "The pool's fallback bills " code { "{candidate.id}" } " at these prices." }
            } else {
                p { class: "muted", "No preset describes " code { "{candidate.id}" } ". Enter what the provider allows." }
            }
            div { class: "field-row",
                Field { label: "Context window", id: "candidate-context", error: shown(0), required: true,
                    NumberInput { id: "candidate-context", value: typed.read().input_tokens.clone(), suffix: "tokens",
                        invalid: shown(0).is_some(), oninput: move |v| typed.write().input_tokens = v }
                }
                Field { label: "Max output", id: "candidate-output", error: shown(1), required: true,
                    NumberInput { id: "candidate-output", value: typed.read().output_tokens.clone(), suffix: "tokens",
                        invalid: shown(1).is_some(), oninput: move |v| typed.write().output_tokens = v }
                }
            }
            div { class: "field-row",
                Field { label: "Input price", id: "candidate-input-price", error: shown(2), required: needs_price, help: price_help.to_string(),
                    MoneyInput { id: "candidate-input-price", value: typed.read().input_price.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: shown(2).is_some(), oninput: move |v| typed.write().input_price = v }
                }
                Field { label: "Output price", id: "candidate-output-price", error: shown(3), required: needs_price,
                    MoneyInput { id: "candidate-output-price", value: typed.read().output_price.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: shown(3).is_some(), oninput: move |v| typed.write().output_price = v }
                }
            }
            Field { label: "Cached input price", id: "candidate-cached-price", error: shown(4), required: false,
                help: "Prompt tokens served from the provider's cache. Blank bills them as input.",
                MoneyInput { id: "candidate-cached-price", value: typed.read().cached_price.clone(), placeholder: "0.00", suffix: "per 1M",
                    invalid: shown(4).is_some(), oninput: move |v| typed.write().cached_price = v }
            }
            footer { class: "modal-actions",
                button { r#type: "button", class: "button", onclick: move |_| onclose.call(()), "Cancel" }
                button { r#type: "button", class: "button primary", onclick: save, "Use these" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Typed, check};

    fn typed(input: &str, output: &str, price: &str) -> Typed {
        Typed {
            input_tokens: input.into(),
            output_tokens: output.into(),
            input_price: price.into(),
            output_price: String::new(),
            cached_price: String::new(),
        }
    }

    #[test]
    fn limits_are_required_and_prices_only_when_a_fallback_bills() {
        let ok = check(&typed("128K", "8,192", ""), false).unwrap();
        assert_eq!((ok.limits, ok.prices), ((128_000, 8_192), None));
        let problems = check(&typed("8", "16", ""), true).err().unwrap();
        assert!(problems[1].is_some() && problems[2].is_some());
        let priced = check(&typed("128K", "8K", "1.50"), true).unwrap();
        assert_eq!(priced.prices.map(|p| p.input), Some(1_500_000));
        assert_eq!(priced.prices.and_then(|p| p.cached), None);
    }

    #[test]
    fn a_cached_price_is_kept_and_cannot_exceed_input() {
        let mut t = typed("128K", "8K", "1.50");
        t.cached_price = "0.15".into();
        let prices = check(&t, true).unwrap().prices.unwrap();
        assert_eq!((prices.input, prices.cached), (1_500_000, Some(150_000)));
        t.cached_price = "2".into();
        assert!(check(&t, true).err().unwrap()[4].is_some());
        // Cached alone has no input rate to sit under.
        let mut alone = typed("128K", "8K", "");
        alone.cached_price = "0.15".into();
        assert!(check(&alone, false).err().unwrap()[4].is_some());
        t.cached_price = "cheap".into();
        assert!(check(&t, true).err().unwrap()[4].is_some());
    }

    #[test]
    fn reopening_the_drawer_prepopulates_saved_prices() {
        let candidate = super::Candidate {
            id: "m1".into(),
            name: "Model 1".into(),
            limits: Some((128_000, 8_192)),
            prices: Some(super::Prices {
                input: 1_500_000,
                output: 6_000_000,
                cached: Some(150_000),
                long_context: None,
            }),
            capabilities: Vec::new(),
            timeout_seconds: 900,
            is_preset: false,
            existing: None,
            variant: None,
        };
        let typed = Typed::from_candidate(&candidate);
        assert_eq!(typed.input_price, "1.50");
        assert_eq!(typed.output_price, "6.00");
        assert_eq!(typed.cached_price, "0.15");
        let saved = check(&typed, true).unwrap().prices.unwrap();
        assert_eq!(
            (saved.input, saved.output, saved.cached),
            (1_500_000, 6_000_000, Some(150_000))
        );
    }
}
