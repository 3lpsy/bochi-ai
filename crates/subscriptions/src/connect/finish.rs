use super::{
    account::{SignIn, Target, link},
    connected::connected,
    session::{self, Outcome},
};
use crate::{
    SubscriptionError::{self, Invalid},
    catalog::{ProviderConfigData, Result, decode, now},
    credentials,
    oauth::{authorization_code, pasted_code},
    oauth_config,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_subscriptions::{SubscriptionConnectCallbackData, SubscriptionConnectedData};
use validator::Validate;

/// Finishes a sign-in from what the operator pasted, creating or re-authenticating the account.
pub async fn complete_connect(
    store: &RecordStore,
    owner: &str,
    state: &str,
    body: &SubscriptionConnectCallbackData,
    transport: &crate::Transport,
) -> Result<SubscriptionConnectedData> {
    if body.validate().is_err() {
        return Err(Invalid(
            "Paste the address your browser ended on after signing in.",
        ));
    }
    let (row, mut pending) = session::load(store, owner, state).await?;
    if pending.outcome.is_some() || pending.claimed {
        return Err(SubscriptionError::Conflict);
    }
    if pending.expires <= now() {
        return Err(Invalid("This sign-in expired. Start again."));
    }
    // A paste that is not this sign-in's callback is refused before the session is claimed.
    let code = pasted_code(&body.response, &redirect_uri(store, &pending).await?, state)?;
    // Claim the session before network I/O so a second paste cannot exchange the same code.
    pending.claimed = true;
    let claimed = session::save(store, state, &pending, Some(row.version)).await?;
    let result = finish(store, &pending, &code, state, transport).await;
    pending.outcome = Some(match &result {
        Ok(done) => Outcome::Connected(done.clone()),
        Err(e) => Outcome::Failed(e.to_string()),
    });
    session::save(store, state, &pending, Some(claimed.version)).await?;
    result
}

// The redirect the sign-in's authorize address named, read from its provider.
async fn redirect_uri(store: &RecordStore, pending: &session::Session) -> Result<String> {
    let row = store
        .get("providers", &pending.provider)
        .await?
        .ok_or(Invalid("The provider changed during sign-in. Start again."))?;
    let provider: ProviderConfigData = decode(&row.data)?;
    Ok(oauth_config::redirect_uri(&provider)?.to_owned())
}

async fn finish(
    store: &RecordStore,
    pending: &session::Session,
    code: &str,
    state: &str,
    transport: &crate::Transport,
) -> Result<SubscriptionConnectedData> {
    let row = store
        .get("providers", &pending.provider)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    if row.incarnation != pending.provider_incarnation || row.version != pending.provider_version {
        return Err(Invalid("The provider changed during sign-in. Start again."));
    }
    let provider: ProviderConfigData = decode(&row.data)?;
    if !provider.enabled {
        return Err(Invalid(super::start::disabled(provider.kind)));
    }
    let body = authorization_code(
        &provider,
        code,
        &pending.verifier,
        state,
        transport.subscription()?,
    )
    .await
    .map_err(|e| match e {
        SubscriptionError::Unauthorized => {
            Invalid("The provider rejected the code. Sign in again.")
        }
        other => other,
    })?;
    let body = crate::antigravity::describe(provider.kind, body, transport.subscription()?).await?;
    let token =
        credentials::parse(provider.kind, &body).map_err(|_| SubscriptionError::Upstream)?;
    let who = credentials::identity(provider.kind, &body);
    let sign_in = SignIn {
        kind: provider.kind,
        who: &who,
        plan: pending.plan,
        name: pending.name.clone(),
        target: pending
            .account
            .as_deref()
            .map_or(Target::Match, Target::Account),
    };
    let linked = link(store, &row, sign_in, &token).await?;
    connected(store, &row, linked, who.email, &token).await
}
