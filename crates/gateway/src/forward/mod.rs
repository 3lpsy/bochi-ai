mod attempt;
mod headers;
mod send;

pub(crate) use attempt::send_attempt;
pub(crate) use send::{Hold, Outgoing, UpstreamReply, send};

#[cfg(test)]
mod tests;
