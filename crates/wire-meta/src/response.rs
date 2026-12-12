use serde::{Serialize, de::DeserializeOwned};

/// Only DTOs intended for an API response opt in to typed response decoding.
pub trait ResponsableData: Serialize + DeserializeOwned {}

impl<T: ResponsableData> ResponsableData for Vec<T> {}
