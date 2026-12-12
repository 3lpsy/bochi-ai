use bochi_ai_webui_kit_form::{parse_count, parse_decimal};
use serde::{Deserialize, Serialize};

/// The optional sampling parameters as typed. Empty means the model's default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Params {
    pub temperature: String,
    pub max_tokens: String,
}

/// The parameters checked for sending.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Checked {
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
}

/// What is wrong with each parameter, so only the field at fault is flagged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParamErrors {
    pub temperature: Option<String>,
    pub max_tokens: Option<String>,
}

pub const TEMPERATURE_MIN: f64 = 0.0;
pub const TEMPERATURE_MAX: f64 = 2.0;
pub const TEMPERATURE_STEP: f64 = 0.1;

impl Params {
    /// Temperature runs 0 to 2; max tokens 1 to the model's output limit when it has one.
    pub fn check(&self, max_output: Option<u32>) -> Result<Checked, ParamErrors> {
        let mut errors = ParamErrors::default();
        let temperature = parse_decimal(&self.temperature, TEMPERATURE_MIN, TEMPERATURE_MAX)
            .unwrap_or_else(|_| {
                errors.temperature = Some("Enter a number from 0 to 2.".into());
                None
            });
        let cap = max_output.filter(|cap| *cap > 0);
        let max_tokens = match self.max_tokens.trim() {
            "" => None,
            text => {
                let count = parse_count(text)
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n >= 1 && cap.is_none_or(|cap| *n <= cap));
                if count.is_none() {
                    errors.max_tokens = Some(match cap {
                        Some(cap) => format!(
                            "Enter a whole number from 1 to {}, this model's output limit.",
                            bochi_ai_webui_format::number(cap.into())
                        ),
                        None => "Enter a whole number of 1 or more.".into(),
                    });
                }
                count
            }
        };
        if errors == ParamErrors::default() {
            Ok(Checked {
                temperature,
                max_tokens,
            })
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Params;

    fn typed(temperature: &str, max_tokens: &str) -> Params {
        Params {
            temperature: temperature.into(),
            max_tokens: max_tokens.into(),
        }
    }

    #[test]
    fn blank_parameters_are_defaults_and_typed_ones_are_read() {
        assert_eq!(Params::default().check(Some(8)).unwrap().max_tokens, None);
        let checked = typed("0.7", "1,024").check(Some(32_768)).unwrap();
        assert_eq!(
            (checked.temperature, checked.max_tokens),
            (Some(0.7), Some(1024))
        );
        assert_eq!(typed("", "4k").check(None).unwrap().max_tokens, Some(4000));
    }

    #[test]
    fn only_the_parameter_at_fault_is_flagged() {
        let over = typed("0.7", "1,024").check(Some(512)).unwrap_err();
        assert_eq!(over.temperature, None);
        assert_eq!(
            over.max_tokens.as_deref(),
            Some("Enter a whole number from 1 to 512, this model's output limit.")
        );
        for temperature in ["3", "hot", "-0.1"] {
            let errors = typed(temperature, "64").check(None).unwrap_err();
            assert!(errors.temperature.is_some(), "{temperature}");
            assert_eq!(errors.max_tokens, None);
        }
        for max_tokens in ["0", "-5", "1.5", "9999999999"] {
            let errors = typed("", max_tokens).check(None).unwrap_err();
            assert!(errors.max_tokens.is_some(), "{max_tokens}");
        }
    }
}
