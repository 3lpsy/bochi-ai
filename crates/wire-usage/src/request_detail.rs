use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One stored request as the gateway's accounting writes it. Prompts and responses are not stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RequestLogDetailData {
    pub created_at: Option<DateTime<Utc>>,
    /// The model alias the caller asked for.
    pub model: Option<String>,
    pub key: Option<String>,
    pub team: Option<String>,
    pub session_id: Option<String>,
    /// The API path the caller used, such as `/v1/chat/completions`.
    pub path: Option<String>,
    pub status: Option<i64>,
    pub outcome: Option<String>,
    pub duration_ms: Option<i64>,
    /// Milliseconds until the first streamed output; none for a whole-body reply.
    pub ttft_ms: Option<i64>,
    pub input_tokens: Option<i64>,
    pub cached_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub spend_micros: Option<i64>,
    /// The charge is the reservation, not a priced count, because tokens were not reported.
    pub estimated_charge: bool,
    /// A subscription plan covered the request, so its zero spend is not a price.
    pub served_by_plan: bool,
    /// The model name sent to the provider, which may differ from the alias.
    pub upstream_model: Option<String>,
    /// The caller's short user agent, such as `OpenAI/Python 1.54.0`.
    pub client: Option<String>,
    /// The provider, pool or subscription account that served the request.
    pub account: Option<String>,
    /// Routing steps in order, such as a skipped account and why.
    pub decisions: Vec<String>,
}

impl bochi_ai_wire_meta::RecordFields for RequestLogDetailData {}

#[cfg(test)]
mod tests {
    use super::RequestLogDetailData;

    #[test]
    fn a_restart_record_with_nulls_still_reads() {
        let row: RequestLogDetailData = serde_json::from_str(
            r#"{"model":"m","key":"vk-1","team":"t","session_id":null,"path":null,"status":503,
            "input_tokens":0,"output_tokens":0,"cached_tokens":0,"spend_micros":12,"estimated_charge":true,
            "duration_ms":null,"account":null,"decisions":["settled"],"created_at":"2026-12-05T10:00:00+00:00",
            "outcome":"Interrupted by restart","reserved":12}"#,
        )
        .unwrap();
        assert_eq!(row.status, Some(503));
        assert!(row.estimated_charge && row.path.is_none());
        assert_eq!(row.decisions, ["settled"]);
    }
}
