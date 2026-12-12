/// The display hint kept for a bearer: its scheme prefix and last four characters.
/// Four characters of a 256-bit secret identify it to the operator without weakening it.
pub fn secret_hint(secret: &str) -> String {
    let prefix = secret.split_once('-').map_or("", |(scheme, _)| scheme);
    let tail: String = secret
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if prefix.is_empty() {
        format!("…{tail}")
    } else {
        format!("{prefix}-…{tail}")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hints_keep_only_the_scheme_and_the_last_four_characters() {
        assert_eq!(super::secret_hint("sk-abcdefgh1234"), "sk-…1234");
        assert_eq!(super::secret_hint("abc"), "…abc");
    }
}
