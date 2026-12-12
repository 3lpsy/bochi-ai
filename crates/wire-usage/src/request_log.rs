use bochi_ai_wire_meta::{ResponsableData, is_valid_id};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestOutcomeFilter {
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RequestLogListParams {
    pub page: usize,
    pub page_size: usize,
    pub request_id: Option<String>,
    pub search: String,
    pub team: Option<String>,
    pub model: Option<String>,
    pub key: Option<String>,
    /// The subscription account that served the request.
    pub account: Option<String>,
    pub outcome: Option<RequestOutcomeFilter>,
    /// Inclusive lower and exclusive upper bound on the request time.
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
}
impl Default for RequestLogListParams {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 50,
            request_id: None,
            search: String::new(),
            team: None,
            model: None,
            key: None,
            account: None,
            outcome: None,
            since: None,
            until: None,
        }
    }
}
impl RequestLogListParams {
    pub fn is_valid(&self) -> bool {
        (1..=1_000_000).contains(&self.page)
            && (1..=100).contains(&self.page_size)
            && self.search.len() <= 128
            && !self.search.chars().any(char::is_control)
            && self.request_id.as_deref().is_none_or(is_valid_id)
            && self.team.as_deref().is_none_or(is_valid_id)
            && self.model.as_deref().is_none_or(is_valid_id)
            && self.key.as_deref().is_none_or(is_valid_id)
            && self.account.as_deref().is_none_or(is_valid_id)
            && match (self.since, self.until) {
                (Some(since), Some(until)) => since < until,
                _ => true,
            }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestLogSummaryData {
    pub request_id: String,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    pub model: Option<String>,
    pub status: Option<i64>,
    pub duration_ms: Option<i64>,
    pub team: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub input_tokens: Option<i64>,
    #[serde(default)]
    pub output_tokens: Option<i64>,
    #[serde(default)]
    pub spend_micros: Option<i64>,
    #[serde(default)]
    pub served_by_plan: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestLogListData {
    pub items: Vec<RequestLogSummaryData>,
    pub total: u64,
    pub page: usize,
    pub page_size: usize,
    /// Sums over every request the filters match, not only this page.
    #[serde(default)]
    pub totals: RequestLogTotalsData,
}
impl ResponsableData for RequestLogListData {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RequestLogTotalsData {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub spend_micros: i64,
    /// Requests a subscription plan covered; their spend is zero.
    pub plan_requests: i64,
}
