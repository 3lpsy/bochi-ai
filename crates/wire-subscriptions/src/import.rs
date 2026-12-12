use bochi_ai_wire_meta::{validate_catalog_id, validate_label};
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

/// Creates (or, matched by email, updates) an account from an uploaded credential file, the
/// `auth.json` a CLI or CLIProxyAPI writes. Answers like a finished sign-in.
#[derive(Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(schema(function = "validate_import"))]
pub struct SubscriptionConnectImportData {
    pub kind: ProviderKind,
    #[validate(custom(function = "validate_object"))]
    pub credential: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SubscriptionPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_label"))]
    pub name: Option<String>,
    /// Where a file that names no account goes. Without it such a file is refused with the
    /// code `IMPORT_NEEDS_ACCOUNT` while the provider has accounts it could belong to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<ImportInto>,
}

/// The operator's answer for a credential file without an email.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportInto {
    /// Replace this account's credential.
    Account(String),
    /// Create a new account.
    New,
}

/// The error code of the refusal for a file that names no account; the wizard answers it
/// with `into`.
pub const IMPORT_NEEDS_ACCOUNT: &str = "import_needs_account";

fn validate_import(body: &SubscriptionConnectImportData) -> Result<(), ValidationError> {
    if body.kind == ProviderKind::Compatible {
        return Err(ValidationError::new("kind"));
    }
    match &body.into {
        Some(ImportInto::Account(id)) => validate_catalog_id(id),
        _ => Ok(()),
    }
}
fn validate_object(value: &serde_json::Value) -> Result<(), ValidationError> {
    value
        .is_object()
        .then_some(())
        .ok_or_else(|| ValidationError::new("object"))
}
