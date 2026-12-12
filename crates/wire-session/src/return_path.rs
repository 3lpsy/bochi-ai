use serde::{Deserialize, Serialize};
use url::form_urlencoded::{Serializer, parse};

/// The query of `GET /api/auth/login`: where the console returns after sign-in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoginParams {
    pub next: Option<String>,
}

/// Old playground bookmarks can carry a key selection. Only the model belongs in the redirect.
pub fn clean_playground_location(location: &str) -> Option<String> {
    let (base, fragment) = match location.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (location, None),
    };
    let (path, query) = base.split_once('?').unwrap_or((base, ""));
    if path.trim_end_matches('/') != "/playground" {
        return None;
    }
    let pairs = parse(query.as_bytes());
    let query_has_key = pairs
        .clone()
        .any(|(name, _)| name.eq_ignore_ascii_case("key"));
    let fragment_has_key = fragment.is_some_and(is_key_fragment);
    if !query_has_key && !fragment_has_key {
        return None;
    }
    let model = pairs
        .into_iter()
        .find(|(name, value)| name == "model" && !value.is_empty());
    Some(match model {
        Some((_, value)) => format!(
            "/playground?{}",
            Serializer::new(String::new())
                .append_pair("model", &value)
                .finish()
        ),
        None => "/playground".into(),
    })
}

fn is_key_fragment(fragment: &str) -> bool {
    let trimmed = fragment.trim_start_matches('?');
    parse(trimmed.as_bytes()).any(|(name, _)| name.eq_ignore_ascii_case("key"))
        || fragment.to_ascii_lowercase().contains("key=")
}

/// A same-origin console path: one leading `/`, printable ASCII, no backslash, not the API.
/// `//host` and `/\host` are refused because browsers read them as another origin.
pub fn is_return_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    (1..=512).contains(&bytes.len())
        && bytes[0] == b'/'
        && !matches!(bytes.get(1), Some(b'/' | b'\\'))
        && bytes.iter().all(|b| b.is_ascii_graphic() && *b != b'\\')
        && path != "/api"
        && !path.starts_with("/api/")
        && !path.starts_with("/api?")
        && clean_playground_location(path).is_none()
}

#[cfg(test)]
mod tests {
    use super::{clean_playground_location, is_return_path};

    #[test]
    fn console_paths_pass() {
        for path in [
            "/",
            "/keys/vk-1",
            "/requests?key=vk-1&page=2",
            "/usage#top",
            "/playground",
            "/playground?model=gpt-4",
            "/playground#top",
        ] {
            assert!(is_return_path(path), "{path}");
        }
    }

    #[test]
    fn playground_key_query_and_fragment_are_cleaned_and_refused() {
        assert_eq!(
            clean_playground_location("/playground#key=vk-123").as_deref(),
            Some("/playground")
        );
        assert_eq!(
            clean_playground_location("/playground?model=demo#key=vk-123").as_deref(),
            Some("/playground?model=demo")
        );
        assert_eq!(
            clean_playground_location("/playground?key=vk-123#foo").as_deref(),
            Some("/playground")
        );
        assert_eq!(
            clean_playground_location("/playground?key=vk-123&model=demo#foo").as_deref(),
            Some("/playground?model=demo")
        );
        assert_eq!(
            clean_playground_location("/playground#foo&KEY=vk-123").as_deref(),
            Some("/playground")
        );
        for path in [
            "/playground#key=vk-123",
            "/playground?key=vk-123#foo",
            "/playground?model=demo#key=vk-123",
            "/playground/#?key=vk-123",
        ] {
            assert!(!is_return_path(path), "{path}");
        }
    }

    #[test]
    fn other_origins_and_the_api_are_refused() {
        for path in [
            "",
            "keys",
            "//evil.example/x",
            "/\\evil.example",
            "/a\\b",
            "https://evil.example",
            "/a b",
            "/a\tb",
            "/caf\u{e9}",
            "/api",
            "/api/admin/keys",
            "/api?x=1",
        ] {
            assert!(!is_return_path(path), "{path:?}");
        }
        assert!(!is_return_path(&format!("/{}", "a".repeat(512))));
    }
}
