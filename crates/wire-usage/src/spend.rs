use bochi_ai_wire_meta::NumberedPageParams;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpendLogListData {
    pub data: Vec<SpendLogData>,
    pub total: u64,
    pub total_pages: u64,
    pub page: usize,
    pub page_size: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpendLogData {
    pub request_id: String,
    pub api_key: Option<String>,
    pub team_id: Option<String>,
    pub model: Option<String>,
    pub status: Option<u16>,
    #[serde(rename = "startTime")]
    pub start_time: Option<String>,
    pub session_id: Option<String>,
    pub total_tokens: i64,
    pub spend: f64,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub cache_read_input_tokens: Option<i64>,
}

impl bochi_ai_wire_meta::ResponsableData for SpendLogListData {}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SpendLogListParams {
    pub api_key: Option<String>,
    pub team_id: Option<String>,
    pub session_id: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    #[serde(flatten)]
    pub page: NumberedPageParams,
}
