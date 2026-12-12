use bochi_ai_access::{AccessError, decode_record, key_ops::expiry};
use bochi_ai_wire_keys::{VirtualKeyFields, VirtualKeyGenerateData};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyMutation {
    pub key: Option<String>,
    // These fields return a gateway validation error after key lookup.
    #[serde(default, deserialize_with = "present")]
    max_budget: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    budget_id: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    user_id: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    expires: Option<Value>,
    #[serde(flatten)]
    fields: VirtualKeyFields,
}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

impl KeyMutation {
    pub fn fields(self) -> Result<VirtualKeyFields, AccessError> {
        let max_budget = self.max_budget.map(decode_record).transpose()?;
        let budget_id = self.budget_id.map(decode_record).transpose()?;
        let duration_expiry = self.fields.duration.as_deref().map(expiry).transpose()?;
        let expires = self
            .expires
            .map(decode_record)
            .transpose()?
            .or(duration_expiry.map(Some));
        Ok(VirtualKeyFields {
            max_budget,
            budget_id,
            duration: None,
            expires,
            user_id: self.user_id.map(decode_record).transpose()?,
            ..self.fields
        })
    }

    pub fn generate(mut self) -> Result<VirtualKeyGenerateData, AccessError> {
        let key = self.key.take();
        Ok(VirtualKeyGenerateData {
            key,
            fields: self.fields()?,
        })
    }
}
