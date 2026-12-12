use dioxus::{prelude::history, router::exports::percent_encoding::percent_decode_str};
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub struct RouteQuery(String);

impl From<&str> for RouteQuery {
    fn from(decoded: &str) -> Self {
        // Dioxus decodes the whole query before routing. Preserve escaped delimiters in user IDs
        // when the router canonicalizes the current address on refresh.
        let route = dioxus::core::Runtime::try_current()
            .map(|_| history().current_route())
            .unwrap_or_default();
        let raw = route
            .split('#')
            .next()
            .and_then(|route| route.split_once('?').map(|(_, query)| query))
            .filter(|query| percent_decode_str(query).decode_utf8_lossy() == decoded);
        Self(raw.unwrap_or(decoded).to_owned())
    }
}

impl Display for RouteQuery {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
