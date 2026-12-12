use opentelemetry::trace::TraceContextExt;
use opentelemetry::{Context, KeyValue};

/// The console user or key owner a request acts for: an id, never a name.
pub const ACTOR_ATTRIBUTE: &str = "bochi.actor_id";
/// The team a request is billed to.
pub const TEAM_ATTRIBUTE: &str = "bochi.team_id";

/// Whether a value is an id and nothing else: short, and only letters, digits, `.`, `_`, `-`.
/// What does not pass is never attached to a span.
pub fn is_plain_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

fn note(key: &'static str, value: &str) {
    if is_plain_id(value) {
        let context = Context::current();
        context
            .span()
            .set_attribute(KeyValue::new(key, value.to_owned()));
    }
}

/// Names the actor on the current span and the lines logged in the request's span.
pub fn note_actor(user_id: &str) {
    if is_plain_id(user_id) {
        tracing::Span::current().record("user_id", user_id);
    }
    note(ACTOR_ATTRIBUTE, user_id);
}

/// Names the team a request is billed to, the same way.
pub fn note_team(team_id: &str) {
    if is_plain_id(team_id) {
        tracing::Span::current().record("team_id", team_id);
    }
    note(TEAM_ATTRIBUTE, team_id);
}
