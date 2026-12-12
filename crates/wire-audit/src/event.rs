use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditEventData {
    pub id: i64,
    pub occurred_at: String,
    pub operation_id: String,
    pub actor: String,
    pub method: String,
    pub route: String,
    pub event: String,
    pub resource: Option<String>,
    pub resource_id: Option<String>,
    pub version: Option<i64>,
    pub status: Option<u16>,
}
impl bochi_ai_wire_meta::ResponsableData for AuditEventData {}
