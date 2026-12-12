use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::marker::PhantomData;

// Validate against the read contract while retaining omitted fields in older stored JSON.
#[derive(Serialize)]
#[serde(transparent)]
pub struct StoredDocument<T> {
    value: Value,
    #[serde(skip)]
    schema: PhantomData<T>,
}

impl<T: DeserializeOwned> StoredDocument<T> {
    pub fn checked(value: Value) -> Result<Self, serde_json::Error> {
        T::deserialize(&value)?;
        Ok(Self {
            value,
            schema: PhantomData,
        })
    }

    pub fn into_value(self) -> Value {
        self.value
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for StoredDocument<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::checked(Value::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}
