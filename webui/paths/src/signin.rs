use bochi_ai_wire_session::is_return_path;
use url::form_urlencoded::byte_serialize;

/// The `next` query value of a sign-in page, kept only when it is a same-origin console path.
pub fn return_path(query: &str) -> Option<String> {
    let route = format!("?{}", query.trim_start_matches('?'));
    super::param(&route, "next")
        .filter(|next| is_return_path(next) && next != "/" && !next.starts_with("/signin"))
}

/// `/signin`, carrying `next` when it is worth returning to.
pub fn sign_in(next: Option<&str>) -> String {
    with_next("/signin", next)
}

/// `/signin/recovery`, the bootstrap-token sign-in, carrying `next` the same way.
pub fn recovery(next: Option<&str>) -> String {
    with_next("/signin/recovery", next)
}

/// The OIDC login route, which returns to `next` after the provider signs the person in.
pub fn login(next: Option<&str>) -> String {
    with_next("/api/auth/login", next)
}

fn with_next(base: &str, next: Option<&str>) -> String {
    match next.filter(|n| is_return_path(n) && *n != "/" && !n.starts_with("/signin")) {
        Some(next) => format!(
            "{base}?next={}",
            byte_serialize(next.as_bytes()).collect::<String>()
        ),
        None => base.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{login, recovery, return_path, sign_in};

    #[test]
    fn next_round_trips_and_unsafe_values_drop() {
        let to = sign_in(Some("/requests?key=vk-1&page=2"));
        assert_eq!(to, "/signin?next=%2Frequests%3Fkey%3Dvk-1%26page%3D2");
        let query = to.split_once('?').unwrap().1;
        assert_eq!(
            return_path(query).as_deref(),
            Some("/requests?key=vk-1&page=2")
        );
        assert_eq!(login(Some("/keys")), "/api/auth/login?next=%2Fkeys");
        assert_eq!(recovery(None), "/signin/recovery");
        for unsafe_next in [
            "//evil.example",
            "https://evil.example",
            "/",
            "/signin/recovery",
        ] {
            assert_eq!(sign_in(Some(unsafe_next)), "/signin", "{unsafe_next}");
        }
        assert_eq!(return_path("?next=%2F%2Fevil.example"), None);
        assert_eq!(return_path(""), None);
    }
}
