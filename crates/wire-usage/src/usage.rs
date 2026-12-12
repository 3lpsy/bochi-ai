use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageReportData {
    pub rows: Vec<DailyUsageData>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyUsageData {
    pub date: NaiveDate,
    pub team: String,
    pub key: String,
    pub model: String,
    #[serde(default)]
    pub requests: i64,
    #[serde(default)]
    pub successful: i64,
    #[serde(default)]
    pub input_tokens: i64,
    #[serde(default)]
    pub cached_tokens: i64,
    #[serde(default)]
    pub output_tokens: i64,
    #[serde(default)]
    pub spend_micros: i64,
    /// Requests a subscription plan covered; their spend is zero.
    #[serde(default)]
    pub plan_requests: i64,
}

impl bochi_ai_wire_meta::ResponsableData for UsageReportData {}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageListParams {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub team: Option<String>,
    pub key: Option<String>,
    pub model: Option<String>,
}
