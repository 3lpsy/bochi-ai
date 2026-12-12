use super::account::Account;
pub(crate) use bochi_ai_webui_account_state::{Credential, Routing};

/// The shared state vocabulary, read from a joined account.
pub(crate) fn credential(account: &Account) -> Credential {
    Credential::of(account.status.as_ref(), account.status_read)
}
pub(crate) fn routing(account: &Account, now: i64) -> Routing {
    Routing::of(
        account.status.as_ref(),
        account.status_read,
        account.enabled,
        now,
    )
}
