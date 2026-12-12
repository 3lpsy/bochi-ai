use super::{
    account::{SignIn, Target, link},
    connected::connected,
    start::{disabled, provider_for_kind},
};
use crate::{
    SubscriptionError::Invalid,
    catalog::{Kind, Result, SubscriptionAccountConfigData, decode},
    credentials::{self, Identity},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_subscriptions::{
    ImportInto, SubscriptionConnectImportData, SubscriptionConnectedData, is_email,
};
use serde_json::Value;
use validator::Validate;

/// Creates an account from an uploaded credential file, or updates the one with its email. A
/// file without an email lands where the operator says, since nothing else tells accounts apart.
pub async fn import_connect(
    store: &RecordStore,
    body: &SubscriptionConnectImportData,
) -> Result<SubscriptionConnectedData> {
    if body.validate().is_err() {
        return Err(Invalid("Upload a Claude or ChatGPT credential file."));
    }
    // A kind without a credential file needs what only its sign-in looks up.
    let is_importable = bochi_ai_provider_catalog::entries()
        .iter()
        .filter(|e| e.kind == body.kind)
        .any(|e| {
            e.sign_in
                .as_ref()
                .is_some_and(|s| s.credential_file.is_some())
        });
    if !is_importable {
        return Err(Invalid(
            "This provider takes no credential file. Sign in instead.",
        ));
    }
    if body.plan.is_some_and(|p| !p.is_offered_by(body.kind)) {
        return Err(Invalid("that plan is not sold for this provider"));
    }
    // Read the file before touching providers, so a wrong file creates nothing.
    let token = credentials::parse(body.kind, &body.credential)?;
    // A named account keeps its own provider, which need not be the kind's first one.
    let (row, provider) = match &body.into {
        Some(ImportInto::Account(id)) => {
            let a = crate::accounts::account(store, id).await?;
            if a.provider.kind != body.kind {
                return Err(Invalid("That file belongs to another provider."));
            }
            (a.provider_row, a.provider)
        }
        _ => provider_for_kind(store, body.kind).await?,
    };
    if !provider.enabled {
        return Err(Invalid(disabled(provider.kind)));
    }
    let who = file_identity(provider.kind, &body.credential);
    let target = match &body.into {
        Some(ImportInto::Account(id)) => Target::Named(id),
        Some(ImportInto::New) => Target::New,
        None if who.email.is_none() && has_accounts(store, &row.id).await? => {
            return Err(crate::SubscriptionError::ImportNeedsAccount);
        }
        None => Target::Match,
    };
    let sign_in = SignIn {
        kind: provider.kind,
        who: &who,
        plan: body.plan,
        name: body.name.clone(),
        target,
    };
    let linked = link(store, &row, sign_in, &token).await?;
    connected(store, &row, linked, who.email, &token).await
}

async fn has_accounts(store: &RecordStore, provider: &str) -> Result<bool> {
    Ok(store.list("subscriptions").await?.iter().any(|row| {
        decode::<SubscriptionAccountConfigData>(&row.data).is_ok_and(|a| a.provider == provider)
    }))
}

// CLIProxyAPI's files keep the email at the top level, Claude Code's account file under
// `oauthAccount`; the CLIs' token files keep it in the tokens, or not at all.
fn file_identity(kind: Kind, file: &Value) -> Identity {
    let mut who = credentials::identity(kind, file);
    if who.email.is_none() {
        who.email = file
            .get("email")
            .or_else(|| file.pointer("/oauthAccount/emailAddress"))
            .and_then(Value::as_str)
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| is_email(e));
    }
    who
}
