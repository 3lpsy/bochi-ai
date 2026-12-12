/// A person's name for a provider quota window key.
pub fn window_label(key: &str) -> String {
    let (model, window) = key
        .rsplit_once('/')
        .map_or((None, key), |(m, w)| (Some(m), w));
    let base = match window {
        "five_hour" | "primary_window" => "5-hour".to_string(),
        "seven_day" | "secondary_window" => "Weekly".to_string(),
        "seven_day_oauth_apps" => "Weekly · Apps".to_string(),
        "provider_limit" | "limit" => "Provider limit".to_string(),
        other => match other.strip_prefix("seven_day_") {
            Some(family) => format!("Weekly · {}", capitalized(family)),
            None => capitalized(&other.replace('_', " ")),
        },
    };
    match model {
        Some(model) => format!("{base} · {model}"),
        None => base,
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::window_label;

    #[test]
    fn provider_keys_read_as_windows() {
        assert_eq!(window_label("five_hour"), "5-hour");
        assert_eq!(window_label("seven_day_opus"), "Weekly · Opus");
        assert_eq!(window_label("seven_day_oauth_apps"), "Weekly · Apps");
        assert_eq!(window_label("gpt-5/primary_window"), "5-hour · gpt-5");
        assert_eq!(
            window_label("code-review/secondary_window"),
            "Weekly · code-review"
        );
        assert_eq!(window_label("provider_limit"), "Provider limit");
        assert_eq!(window_label("burst_window"), "Burst window");
    }
}
