/// The host of an `https://` address, without user, port or path. Stored base URLs carry no
/// user part, so one found here means the address is not a plain endpoint and matches nothing.
pub(crate) fn https_host(url: &str) -> Option<&str> {
    let rest = url.trim().strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                host
            } else {
                authority
            }
        });
    (!host.is_empty()).then_some(host)
}
