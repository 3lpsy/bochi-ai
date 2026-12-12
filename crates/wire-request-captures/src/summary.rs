use bochi_ai_wire_meta::ResponsableData;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureSummaryData {
    pub request_id: String,
    pub team: String,
    pub key: String,
    pub user_id: Option<String>,
    pub model: String,
    pub path: String,
    pub session_id: Option<String>,
    pub conversation_id: Option<String>,
    pub status: u16,
    pub captured_at: DateTime<Utc>,
    pub archive_at: DateTime<Utc>,
    pub prune_at: DateTime<Utc>,
    pub archived: bool,
    pub stored_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureListData {
    pub items: Vec<RequestCaptureSummaryData>,
    pub next: Option<crate::RequestCaptureCursorData>,
}
impl ResponsableData for RequestCaptureListData {}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureStorageData {
    pub current_bytes: u64,
    #[serde(default)]
    pub staging_bytes: u64,
    pub archived_bytes: u64,
    pub current_count: u64,
    pub archived_count: u64,
}
impl ResponsableData for RequestCaptureStorageData {}
