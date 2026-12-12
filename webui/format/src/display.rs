use serde_json::Value;

pub fn number(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut output = String::new();
    if value < 0 {
        output.push('-');
    }
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(ch);
    }
    output
}

/// A count with its noun, singular only for exactly one: "1 account", "2,048 accounts".
pub fn count(n: i64, one: &str, many: &str) -> String {
    format!("{} {}", number(n), if n == 1 { one } else { many })
}
pub fn field_text(value: &Value, key: &str) -> String {
    text_value(&value[key])
}
pub fn text_value(value: &Value) -> String {
    match value {
        Value::Null => crate::EMPTY.into(),
        Value::String(s) => s.clone(),
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        Value::Array(rows) => rows.iter().map(text_value).collect::<Vec<_>>().join(", "),
        Value::Object(map) if map.contains_key("account") => map
            .get("account")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        other => other.to_string(),
    }
}

pub fn usd_from_micros(micros: i64) -> String {
    let n = micros.unsigned_abs();
    let sign = if micros < 0 { "-" } else { "" };
    let value = format!("{sign}{}.{:06}", n / 1_000_000, n % 1_000_000);
    value.trim_end_matches('0').trim_end_matches('.').to_owned()
}
pub fn parse_usd_micros(usd: &str) -> Option<i64> {
    let (dollars, fraction) = usd.split_once('.').unwrap_or((usd, ""));
    if usd.is_empty()
        || (dollars.is_empty() && fraction.is_empty())
        || !dollars
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
        || fraction.len() > 6
    {
        return None;
    }
    let dollars = if dollars.is_empty() {
        0
    } else {
        dollars.parse::<i64>().ok()?
    };
    let fraction = format!("{fraction:0<6}").parse::<i64>().ok()?;
    dollars.checked_mul(1_000_000)?.checked_add(fraction)
}

#[cfg(test)]
mod tests {
    use super::{count, parse_usd_micros, usd_from_micros};

    #[test]
    fn counts_pick_the_noun_by_number() {
        assert_eq!(count(1, "account", "accounts"), "1 account");
        assert_eq!(count(0, "account", "accounts"), "0 accounts");
        assert_eq!(count(2048, "policy", "policies"), "2,048 policies");
    }

    #[test]
    fn dollar_edits_preserve_each_microdollar() {
        for (input, micros, output) in [
            ("0", 0, "0"),
            (".000001", 1, "0.000001"),
            ("12.340090", 12_340_090, "12.34009"),
            ("1000000000.000000", 1_000_000_000_000_000, "1000000000"),
        ] {
            assert_eq!(parse_usd_micros(input), Some(micros));
            assert_eq!(usd_from_micros(micros), output);
        }
        for invalid in ["-1", "1e-2", "4.1234567", "100000000000000000000"] {
            assert_eq!(parse_usd_micros(invalid), None);
        }
    }
}
