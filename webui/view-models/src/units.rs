use bochi_ai_webui_format::{money, number};

/// Token counts as people say them: 1M, 256K, 128K. Odd values keep every digit.
pub(crate) fn tokens(n: u32) -> String {
    match n {
        n if n >= 1_000_000 && n.is_multiple_of(1_000_000) => format!("{}M", n / 1_000_000),
        n if n >= 1_048_576 && n.is_multiple_of(1_048_576) => format!("{}M", n / 1_048_576),
        n if n >= 1_000 && n.is_multiple_of(1_000) => format!("{}K", n / 1_000),
        n if n >= 1_024 && n.is_multiple_of(1_024) => format!("{}K", n / 1_024),
        n => number(i64::from(n)),
    }
}

/// A per-million-token price such as "$4.00"; zero reads as "Free" because only local models cost nothing.
pub(crate) fn per_million(micros: i64) -> String {
    if micros == 0 {
        "Free".into()
    } else {
        money(micros)
    }
}

/// "Over 272K tokens: $16.00 in, $60.00 out, $0.80 cached", the long-prompt band in one line.
pub(crate) fn long_context(band: &bochi_ai_wire_models::LongContextPriceData) -> String {
    let cached = band
        .cached_input_micros_per_million
        .map_or_else(String::new, |c| format!(", {} cached", per_million(c)));
    format!(
        "Over {} tokens: {} in, {} out{cached}",
        tokens(band.threshold_tokens),
        per_million(band.input_micros_per_million),
        per_million(band.output_micros_per_million)
    )
}

#[cfg(test)]
mod tests {
    use super::{per_million, tokens};

    #[test]
    fn token_counts_and_prices_read_naturally() {
        assert_eq!(tokens(1_000_000), "1M");
        assert_eq!(tokens(262_144), "256K");
        assert_eq!(tokens(128_000), "128K");
        assert_eq!(tokens(32_768), "32K");
        assert_eq!(tokens(4_097), "4,097");
        assert_eq!(per_million(4_000_000), "$4.00");
        assert_eq!(per_million(0), "Free");
    }
}
