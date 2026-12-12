use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

/// A call carries its JSON body and URL parameters on separate HTTP channels.
pub struct RequestData<'a, D = (), P = ()> {
    pub data: Option<&'a D>,
    pub params: Option<&'a P>,
}

pub trait RequestableData: Serialize + DeserializeOwned {
    fn as_request(&self) -> RequestData<'_, Self> {
        RequestData {
            data: Some(self),
            params: None,
        }
    }
}

pub trait RequestableParams: Serialize + DeserializeOwned {
    fn as_params(&self) -> RequestData<'_, (), Self> {
        RequestData {
            data: None,
            params: Some(self),
        }
    }
}

impl<T: Serialize + DeserializeOwned> RequestableData for T {}
impl<T: Serialize + DeserializeOwned> RequestableParams for T {}

/// With serde(default), omission leaves the field untouched. A present value must decode as T.
/// Use Option<T> for the inner type only when the API permits an explicit null to clear it.
pub fn deserialize_present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}
