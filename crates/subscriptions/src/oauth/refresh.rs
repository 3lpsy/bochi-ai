use super::exchange;
use crate::{
    SubscriptionError, accounts::Account, catalog::Result, credentials, oauth_config, remote,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::Operation;

pub(crate) async fn refresh(store: &RecordStore, a: &Account) -> Result<()> {
    let operation = bochi_ai_admin_audit::AuditOperation::new(
        "subscription-monitor",
        "refresh",
        "subscriptions",
    );
    operation
        .scope(refresh_using(store, a, remote::client()?))
        .await
}
pub(crate) async fn refresh_using(
    store: &RecordStore,
    a: &Account,
    upstream: &reqwest::Client,
) -> Result<()> {
    if !a.provider.enabled {
        return Err(SubscriptionError::Unavailable);
    }
    let mut old = credentials::load(store, &a.row, &a.provider_row)
        .await?
        .ok_or(SubscriptionError::Unauthorized)?;
    let refresh = old
        .tokens
        .refresh
        .take()
        .ok_or(SubscriptionError::Unauthorized)?;
    let client = oauth_config::client_id(&a.provider)?;
    // The database lease fences refresh-token rotation across worker processes.
    let revision = old.claim_refresh(store, &a.row, &a.provider_row).await?;
    let fields = [
        ("grant_type", "refresh_token"),
        ("client_id", client),
        ("refresh_token", refresh.as_str()),
    ];
    let parsed = exchange(Operation::OauthRefresh, &a.provider, &fields, upstream)
        .await
        .and_then(|body| {
            credentials::parse(a.provider.kind, &body).map_err(|_| SubscriptionError::Upstream)
        });
    let mut token = match parsed {
        Ok(token) => token,
        Err(err) => {
            crate::quotas::refresh_error(store, a, &old.tokens, &err).await?;
            return Err(err);
        }
    };
    token.refresh = token.refresh.or(Some(refresh));
    token.account_id = token.account_id.or(old.tokens.account_id);
    token.generation = old.tokens.generation;
    credentials::save(store, &a.row, &a.provider_row, &token, Some(revision)).await?;
    crate::quotas::clear_refresh_error(store, a, &token).await?;
    Ok(())
}
