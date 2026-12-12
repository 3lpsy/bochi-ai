mod accounts;
mod antigravity;
mod candidates;
mod catalog;
mod connect;
mod credential_state;
mod credentials;
mod destination;
mod error;
mod links;
mod models;
mod monitor;
mod oauth;
mod oauth_config;
mod pinned;
mod providers;
mod quota;
mod quotas;
mod rebinding;
mod remote;
mod rotation;

pub use accounts::managed as subscription_credentials;
pub use accounts::refresh_account;
pub use catalog::validate_record;
pub use connect::{
    complete_connect, connect_status, follow_plan_change, import_connect, start_connect,
};
pub use destination::{Destination, preview_pool, resolve};
pub use error::SubscriptionError;
pub use links::{
    validate_links, validate_links_for_in, validate_links_in, validate_provider_links_in,
};
pub use models::provider_models;
pub use monitor::{account_status, start_monitor};
pub use pinned::ensure_pinned;
pub use providers::managed as provider_credentials;
pub use providers::{set_provider_token, set_provider_token_in, test_provider};
pub use quotas::{note_failure, probe_quota};
pub use rebinding::retire_rebound_credentials;
pub use remote::{Transport, builder as client_builder};

#[cfg(test)]
mod tests;
