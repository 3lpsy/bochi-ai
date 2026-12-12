use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct DirectoryDeleteResultData {
    pub deleted: Vec<String>,
}
impl bochi_ai_wire_meta::ResponsableData for DirectoryDeleteResultData {}
