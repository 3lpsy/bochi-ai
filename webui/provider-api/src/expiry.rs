/// Sends the person to sign-in when a data route answers 401, so a list never sits on Retry.
pub(crate) fn on_unauthorized(path: &str) -> bool {
    if is_session_expiry(path) {
        to_sign_in();
        true
    } else {
        false
    }
}

/// A 401 from a data route means the session ended mid-visit. Auth, session and playground
/// routes answer 401 for sign-in or upstream/key failures and handle it themselves.
pub(crate) fn is_session_expiry(path: &str) -> bool {
    !path.starts_with("/api/auth/")
        && !path.starts_with("/api/session")
        && path != "/api/admin/playground"
        && !path.starts_with("/api/admin/playground/")
}

/// Leaves for sign-in, returning to this page afterwards. A sign-in page never redirects to itself.
fn to_sign_in() {
    let Some(location) = web_sys::window().map(|w| w.location()) else {
        return;
    };
    let here = format!(
        "{}{}",
        location.pathname().unwrap_or_default(),
        location.search().unwrap_or_default()
    );
    if !here.starts_with("/signin") {
        let _ = location.replace(&bochi_ai_webui_paths::sign_in(Some(&here)));
    }
}

#[cfg(test)]
mod tests {
    use super::is_session_expiry;

    #[test]
    fn only_data_routes_count_as_an_ended_session() {
        assert!(is_session_expiry("/api/admin/records/keys"));
        assert!(is_session_expiry("/api/spend"));
        assert!(!is_session_expiry("/api/session"));
        assert!(!is_session_expiry("/api/auth/bootstrap"));
        assert!(!is_session_expiry("/api/admin/playground/gpt-4o"));
        assert!(!is_session_expiry("/api/admin/playground"));
    }
}
