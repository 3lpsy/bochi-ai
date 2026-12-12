use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrafficOverviewData {
    pub requests: i64,
    pub successful: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub spend_micros: i64,
    pub accounts: u64,
    pub bucket_minutes: u32,
    pub history: Vec<TrafficBucketData>,
    #[serde(default)]
    pub recent_requests: Vec<RecentRequestData>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentRequestData {
    pub request_id: String,
    pub model: Option<String>,
    pub key_id: Option<String>,
    pub outcome: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrafficBucketData {
    pub start: DateTime<Utc>,
    pub requests: i64,
    pub successful: i64,
}

impl bochi_ai_wire_meta::ResponsableData for TrafficOverviewData {}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrafficOverviewParams {
    pub minutes: Option<i64>,
}
