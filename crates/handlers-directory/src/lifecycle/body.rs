use bochi_ai_access::AccessError;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

// Directory endpoints resolve identifiers and conflicts before validating editable fields.
pub struct DirectoryBody<T> {
    pub(super) raw: Value,
    pub(super) typed: Option<T>,
}
impl<'de, T: DeserializeOwned> Deserialize<'de> for DirectoryBody<T> {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(input)?;
        let typed = T::deserialize(&raw).ok();
        Ok(Self { raw, typed })
    }
}
impl<T> DirectoryBody<T> {
    pub(super) fn checked(self, field: &'static str) -> Result<T, AccessError> {
        self.typed.ok_or(AccessError::Invalid(field))
    }
}
