use crate::{Access, AccessError, validation};
use bochi_ai_record_store::StoreError;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};

/// The user field only sign-in writes; directory edits refuse it.
pub const LAST_SIGN_IN: &str = "last_sign_in_at";

/// Copies the provider's email and name onto the user so pickers can show them, and stamps the sign-in.
/// Invalid claims are skipped; a concurrent edit wins over this refresh.
pub(crate) async fn record(
    access: &Access,
    id: &str,
    email: Option<String>,
    name: Option<String>,
) -> Result<(), AccessError> {
    let Some(row) = access.store.get("users", id).await? else {
        return Ok(());
    };
    let mut data = row.data;
    refresh(&mut data, email, name, Utc::now());
    validation::validate_record("users", &data)?;
    match access.store.put("users", id, data, Some(row.version)).await {
        Ok(_) | Err(StoreError::Conflict) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn refresh(data: &mut Value, email: Option<String>, name: Option<String>, now: DateTime<Utc>) {
    let claims = [
        ("user_email", email.filter(|v| validation::email(v).is_ok())),
        ("user_alias", name.filter(|v| validation::label(v).is_ok())),
    ];
    for (field, value) in claims {
        if let Some(value) = value {
            data[field] = json!(value);
        }
    }
    data[LAST_SIGN_IN] = json!(now.to_rfc3339());
}

#[cfg(test)]
mod tests {
    use super::{LAST_SIGN_IN, refresh};
    use chrono::{TimeZone, Utc};
    use serde_json::json;

    #[test]
    fn sign_in_stamps_the_time_and_keeps_only_valid_claims() {
        let mut data = json!({"user_id":"ada","user_email":"old@example.com","user_alias":"Ada"});
        let at = Utc.with_ymd_and_hms(2026, 12, 5, 9, 30, 0).unwrap();
        refresh(
            &mut data,
            Some("not an email".into()),
            Some("Ada L".into()),
            at,
        );
        assert_eq!(data["user_email"], "old@example.com");
        assert_eq!(data["user_alias"], "Ada L");
        assert_eq!(data[LAST_SIGN_IN], "2026-12-05T09:30:00+00:00");
    }
}
