//! Typed API fixture scenarios for local web UI previews and screenshot captures.

mod data;
mod scenarios;
mod schema;

#[cfg(test)]
mod tests;

pub use scenarios::{CLOCK_EPOCH_MS, bundle, scenario, scenario_names};
pub use schema::{FixtureBundle, Route, SCHEMA_VERSION, Scenario, SseEvent};
