use serde::{Deserialize, Serialize};
use serde_json::Value;
use validator::{Validate, ValidationError, ValidationErrors};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordData<T = Value> {
    pub id: String,
    pub incarnation: String,
    pub version: i64,
    pub data: T,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordStoreData<T = Value> {
    pub id: String,
    pub data: T,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordUpdateData<T = Value> {
    pub version: i64,
    pub data: T,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordDeleteParams {
    pub version: i64,
}
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':' | b'@'))
        && id != "."
        && id != ".."
}

/// IDs a new record may not take: the console serves `/<resource>/new` as the create page.
pub fn is_reserved_id(id: &str) -> bool {
    id == "new"
}

impl crate::ResponsableData for RecordData<Value> {}
pub trait RecordFields: Serialize + serde::de::DeserializeOwned {}

impl<T: RecordFields> crate::ResponsableData for RecordData<T> {}

impl<T: Validate> Validate for RecordStoreData<T> {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if !is_valid_id(&self.id) {
            errors.add("id", ValidationError::new("identifier"));
        } else if is_reserved_id(&self.id) {
            errors.add("id", ValidationError::new("reserved"));
        }
        errors.merge_self("data", self.data.validate());
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
impl<T: Validate> Validate for RecordUpdateData<T> {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if self.version < 1 {
            errors.add("version", ValidationError::new("range"));
        }
        errors.merge_self("data", self.data.validate());
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
