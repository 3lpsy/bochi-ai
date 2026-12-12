use bochi_ai_wire_meta::ResponsableData;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpendReportParams {
    pub key_id: Option<String>,
    pub team_id: Option<String>,
    pub session_id: Option<String>,
    pub from: Option<NaiveDate>,
    pub through: Option<NaiveDate>,
    pub page: usize,
    pub page_size: usize,
}
impl Default for SpendReportParams {
    fn default() -> Self {
        Self {
            key_id: None,
            team_id: None,
            session_id: None,
            from: None,
            through: None,
            page: 1,
            page_size: 50,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpendReportData {
    pub items: Vec<SpendEntryData>,
    pub total: u64,
    pub page: usize,
    pub page_size: usize,
}
impl ResponsableData for SpendReportData {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpendEntryData {
    pub request_id: String,
    pub key_id: Option<String>,
    pub team_id: Option<String>,
    pub model: Option<String>,
    pub status: Option<u16>,
    pub created_at: Option<String>,
    pub session_id: Option<String>,
    pub total_tokens: i64,
    pub spend_micros: i64,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cached_tokens: Option<i64>,
}
