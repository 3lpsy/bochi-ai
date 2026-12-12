use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum UserDeleteData {
    Many { user_ids: Vec<String> },
    One { user_id: String },
}
