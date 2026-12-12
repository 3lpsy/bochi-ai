/// The authorization code and, when present, the state from what the operator pasted.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pasted {
    pub code: String,
    pub state: Option<String>,
}

/// The paste field's label, and its help until the catalog's own hint loads.
pub(crate) const PASTE_LABEL: &str = "Callback URL";
pub(crate) const PASTE_HELP: &str = "After signing in, your browser lands on a localhost page that fails to load. Copy its address and paste it here.";

/// The shape of the address to paste, from the sign-in's own redirect.
pub(crate) fn paste_placeholder(redirect_uri: &str) -> String {
    format!("{redirect_uri}?code=…&state=…")
}

const UNREADABLE: &str = "Copy the whole address from the browser's address bar.";

/// Reads the callback address the browser ended on. A bare code or `code#state` is also read;
/// the gateway checks the address against the sign-in.
pub(crate) fn parse_pasted(raw: &str) -> Result<Pasted, &'static str> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("Paste the callback URL.");
    }
    if text.starts_with("http://") || text.starts_with("https://") {
        let url = url::Url::parse(text).map_err(|_| UNREADABLE)?;
        let find = |name: &str| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
                .filter(|value| !value.is_empty())
        };
        if let Some(error) = find("error") {
            return Err(if error == "access_denied" {
                "Sign-in was cancelled. Start it again."
            } else {
                "The provider refused the sign-in. Start it again."
            });
        }
        let code = find("code").ok_or(UNREADABLE)?;
        return checked(code, find("state"));
    }
    match text.split_once('#') {
        Some((code, state)) => checked(
            code.to_owned(),
            Some(state.to_owned()).filter(|s| !s.is_empty()),
        ),
        None => checked(text.into(), None),
    }
}

fn checked(code: String, state: Option<String>) -> Result<Pasted, &'static str> {
    let fine = |value: &str| {
        (1..=4096).contains(&value.len()) && value.bytes().all(|c| c.is_ascii_graphic())
    };
    if fine(&code) && state.as_deref().is_none_or(fine) {
        Ok(Pasted { code, state })
    } else {
        Err(UNREADABLE)
    }
}

#[cfg(test)]
mod tests {
    use super::{Pasted, parse_pasted, paste_placeholder};

    fn pasted(code: &str, state: Option<&str>) -> Pasted {
        Pasted {
            code: code.into(),
            state: state.map(Into::into),
        }
    }

    #[test]
    fn the_placeholder_shows_the_callback_address() {
        assert_eq!(
            paste_placeholder("http://localhost:54545/callback"),
            "http://localhost:54545/callback?code=…&state=…"
        );
    }

    #[test]
    fn callback_addresses_and_bare_codes_are_read() {
        assert_eq!(
            parse_pasted(" http://localhost:1455/auth/callback?code=abc&state=xyz "),
            Ok(pasted("abc", Some("xyz")))
        );
        assert_eq!(
            parse_pasted("http://localhost:54545/callback?code=abc&state=xyz"),
            Ok(pasted("abc", Some("xyz")))
        );
        assert_eq!(parse_pasted("abc#xyz"), Ok(pasted("abc", Some("xyz"))));
        assert_eq!(parse_pasted("abc"), Ok(pasted("abc", None)));
    }

    #[test]
    fn unusable_pastes_say_what_to_do() {
        assert_eq!(parse_pasted("  "), Err("Paste the callback URL."));
        assert!(parse_pasted("http://localhost/callback?state=xyz").is_err());
        assert!(parse_pasted("two words").is_err());
        assert_eq!(
            parse_pasted("http://localhost/cb?error=access_denied"),
            Err("Sign-in was cancelled. Start it again.")
        );
    }
}
