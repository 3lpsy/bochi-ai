use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum TeamDeleteData {
    Many { team_ids: Vec<String> },
    One { team_id: String },
}
