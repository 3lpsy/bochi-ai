use crate::{SubscriptionError::Invalid, catalog::Result};
use url::Url;

// Longer than any callback address a provider sends; checked before the text is parsed.
const MAX_PASTED: usize = 8192;
const MAX_CODE: usize = 4096;

/// The authorization code out of what the operator pasted after sign-in. The console asks for
/// the address the browser ended on, which must be this sign-in's redirect carrying its state;
/// a bare code or `code#state` is still read.
pub(crate) fn pasted_code(input: &str, redirect_uri: &str, state: &str) -> Result<String> {
    let input = input.trim();
    if input.is_empty() || input.len() > MAX_PASTED || input.chars().any(char::is_control) {
        return Err(Invalid(
            "Paste the address your browser ended on after signing in.",
        ));
    }
    let (code, pasted_state) = match callback_address(input, redirect_uri) {
        Some(url) => read_address(&url, redirect_uri)?,
        None => (input.to_owned(), None),
    };
    // Claude can append the state to the code after a `#`.
    let (code, inline) = match code.split_once('#') {
        Some((code, state)) => (code.to_owned(), Some(state.to_owned())),
        None => (code, None),
    };
    let pasted_state = pasted_state.or(inline.filter(|s| !s.is_empty()));
    if pasted_state.is_some_and(|s| s != state) {
        return Err(Invalid(
            "That address belongs to another sign-in. Use the newest sign-in link.",
        ));
    }
    if code.is_empty() || code.len() > MAX_CODE || !code.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(Invalid(
            "That is not a sign-in address. Copy the whole address from the address bar.",
        ));
    }
    Ok(code)
}

// Browsers may hide the scheme, so an address that starts at the redirect's host still counts.
fn callback_address(input: &str, redirect_uri: &str) -> Option<Url> {
    if let Some((scheme, rest)) = redirect_uri.split_once("://")
        && input.starts_with(rest)
    {
        return Url::parse(&format!("{scheme}://{input}")).ok();
    }
    Url::parse(input).ok().filter(Url::has_host)
}

fn read_address(url: &Url, redirect_uri: &str) -> Result<(String, Option<String>)> {
    let expected = Url::parse(redirect_uri).map_err(|_| Invalid("invalid redirect address"))?;
    if url.origin() != expected.origin() || url.path() != expected.path() {
        return Err(Invalid(
            "That is not the address this sign-in ends on. Copy it from the tab that failed to load.",
        ));
    }
    let find = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
            .filter(|value| !value.is_empty())
    };
    if find("error").is_some() {
        return Err(Invalid("The provider declined the sign-in. Start again."));
    }
    let code = find("code").ok_or(Invalid(
        "That address has no sign-in code. Copy the whole address, including what follows the question mark.",
    ))?;
    let state = find("state");
    if state.is_none() && !code.contains('#') {
        return Err(Invalid(
            "That address is incomplete. Copy the whole address from the address bar.",
        ));
    }
    Ok((code, state))
}
