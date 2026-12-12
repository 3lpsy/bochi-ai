use crate::{
    AccessError,
    budget::Budget,
    team::{Team, User},
};
use bochi_ai_wire_keys::VirtualKeyData;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub fn decode<T: DeserializeOwned>(value: Value) -> Result<T, AccessError> {
    serde_json::from_value(value).map_err(|_| AccessError::Invalid("record"))
}
pub fn id(value: &str) -> Result<(), AccessError> {
    if !bochi_ai_wire_meta::is_valid_id(value) {
        return Err(AccessError::Invalid("identifier"));
    }
    Ok(())
}
pub fn label(value: &str) -> Result<(), AccessError> {
    if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return Err(AccessError::Invalid("label"));
    }
    Ok(())
}
/// A display address, not a verified one: one `@`, a dotted domain, no spaces or controls.
pub fn email(value: &str) -> Result<(), AccessError> {
    let valid = value.len() <= 254
        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
        && value.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.contains('@')
        });
    if !valid {
        return Err(AccessError::Invalid("email"));
    }
    Ok(())
}
pub(crate) fn models(values: &[String]) -> Result<(), AccessError> {
    if values.len() > 256 {
        return Err(AccessError::Invalid("model grants"));
    }
    for value in values {
        if value.is_empty()
            || value.len() > 200
            || value.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(AccessError::Invalid("model"));
        }
    }
    Ok(())
}
pub fn validate_record(kind: &str, data: &Value) -> Result<(), AccessError> {
    match kind {
        "keys" => crate::key::validate_key(&decode::<VirtualKeyData>(data.clone())?),
        "teams" => decode::<Team>(data.clone())?.validate(),
        "users" => decode::<User>(data.clone())?.validate(),
        "budgets" => decode::<Budget>(data.clone())?.validate(),
        _ => Err(AccessError::Invalid("record type")),
    }
}

#[cfg(test)]
mod tests {
    use super::id;

    #[test]
    fn id_rejects_dot_segments_and_allows_at() {
        assert!(id("ops@east").is_ok());
        assert!(id(".").is_err());
        assert!(id("..").is_err());
        assert!(id("").is_err());
    }
}
