use url::form_urlencoded::{Serializer, parse};

fn split_fragment(route: &str) -> (&str, Option<&str>) {
    match route.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (route, None),
    }
}

/// The decoded value of `key` in a route's query, if present and not empty. Values are untrusted.
pub fn param(route: &str, key: &str) -> Option<String> {
    let (base, _) = split_fragment(route);
    let (_, query) = base.split_once('?')?;
    parse(query.as_bytes())
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

/// The route with `key` set to `value`, or removed when `value` is `None` or empty.
pub fn with_param(route: &str, key: &str, value: Option<&str>) -> String {
    let (base, fragment) = split_fragment(route);
    let (path, query) = base.split_once('?').unwrap_or((base, ""));
    let mut pairs = parse(query.as_bytes())
        .filter(|(name, _)| name != key)
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        pairs.push((key.to_owned(), value.to_owned()));
    }
    let query = Serializer::new(String::new()).extend_pairs(&pairs).finish();
    let mut out = if query.is_empty() {
        path.to_owned()
    } else {
        format!("{path}?{query}")
    };
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(fragment);
    }
    out
}

/// `path` with `params` appended as a query string, for links that preselect a choice.
pub fn with_query(path: &str, params: &[(&str, &str)]) -> String {
    params.iter().fold(path.to_owned(), |route, (key, value)| {
        with_param(&route, key, Some(value))
    })
}

#[cfg(test)]
mod tests {
    use super::{param, with_param, with_query};

    #[test]
    fn params_round_trip_through_the_route() {
        let route = with_param("/requests", "key", Some("vk-1"));
        assert_eq!(route, "/requests?key=vk-1");
        let route = with_param(&route, "q", Some("a&b c"));
        assert_eq!(route, "/requests?key=vk-1&q=a%26b+c");
        assert_eq!(param(&route, "q").as_deref(), Some("a&b c"));
        assert_eq!(with_param(&route, "key", None), "/requests?q=a%26b+c");
        assert_eq!(with_param("/keys?page=2", "page", Some("")), "/keys");
        assert_eq!(param("/keys?team=", "team"), None);
        assert_eq!(
            with_query("/models/new", &[("target", "p/1"), ("upstream", "")]),
            "/models/new?target=p%2F1"
        );
    }

    #[test]
    fn fragments_stay_outside_query_parsing_and_rebuilding() {
        assert_eq!(param("/keys?page=2#content", "page").as_deref(), Some("2"));
        assert_eq!(param("/keys#?page=2", "page"), None);
        assert_eq!(
            with_param("/keys#content", "page", Some("2")),
            "/keys?page=2#content"
        );
        assert_eq!(
            with_param("/keys?page=2#content", "page", Some("3")),
            "/keys?page=3#content"
        );
        assert_eq!(
            with_param("/keys?page=2#content", "page", None),
            "/keys#content"
        );
        assert_eq!(
            with_param("/keys?q=a#content", "page", Some("2")),
            "/keys?q=a&page=2#content"
        );
    }
}
