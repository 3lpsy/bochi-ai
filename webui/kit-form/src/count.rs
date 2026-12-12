/// Reads a whole number as people type it: "1,000,000", "1_000", "128K" or "1M" (case-insensitive).
pub fn parse_count(text: &str) -> Option<u64> {
    let text = text.trim().replace([',', '_'], "");
    let (digits, scale) = match text.chars().last()? {
        'k' | 'K' => (&text[..text.len() - 1], 1_000),
        'm' | 'M' => (&text[..text.len() - 1], 1_000_000),
        _ => (text.as_str(), 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()?.checked_mul(scale)
}

/// The value with grouped digits when it reads as a count, else the text unchanged.
pub fn grouped(text: &str) -> String {
    parse_count(text)
        .and_then(|n| i64::try_from(n).ok())
        .map_or_else(|| text.to_owned(), bochi_ai_webui_format::number)
}

/// A stored count as a draft shows it, grouped the way `NumberInput` leaves it after blur.
pub fn count_text(value: impl Into<u64>) -> String {
    grouped(&value.into().to_string())
}

#[cfg(test)]
mod tests {
    use super::{count_text, grouped, parse_count};

    #[test]
    fn counts_accept_separators_and_suffixes() {
        assert_eq!(parse_count("1,000,000"), Some(1_000_000));
        assert_eq!(parse_count(" 128k "), Some(128_000));
        assert_eq!(parse_count("1M"), Some(1_000_000));
        assert_eq!(parse_count("1.5M"), None);
        assert_eq!(parse_count("K"), None);
        assert_eq!(parse_count("-3"), None);
        assert_eq!(grouped("1000000"), "1,000,000");
        assert_eq!(grouped("ten"), "ten");
        assert_eq!(count_text(128_000u32), "128,000");
    }
}
