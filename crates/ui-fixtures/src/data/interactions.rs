use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_pools::{
    PoolPreviewData, PoolStrategy, StaleQuotaPolicy, SubscriptionPoolConfigData,
    SubscriptionPoolData,
};
use bochi_ai_wire_providers::{ProviderConnectionTestData, SubscriptionPlan};
use bochi_ai_wire_request_captures::{
    RequestCaptureBodyData, RequestCaptureContentData, RequestCaptureDetailData,
    RequestCaptureSummaryData,
};
use bochi_ai_wire_usage::RequestLogDetailData;
use serde_json::{Value, json};

use super::audit::{SAMPLE_ARCHIVED_REQUEST_ID, SAMPLE_CONVERSATION_ID};
use super::common::{record, ts};
use super::directory::SAMPLE_TEAM_ID;
use super::keys::SAMPLE_KEY_ID;
use super::subscriptions::SAMPLE_ACCOUNT_ID;

pub const SAMPLE_FAILED_REQUEST_ID: &str = "req-20261205-003";
pub const SAMPLE_EMPTY_POOL_ID: &str = "claude-pro-empty";

pub fn failed_request_detail() -> RecordData<RequestLogDetailData> {
    record(
        SAMPLE_FAILED_REQUEST_ID,
        1,
        RequestLogDetailData {
            created_at: Some(ts(-120)),
            model: Some("claude-sonnet-5-5".to_owned()),
            key: Some(SAMPLE_KEY_ID.to_owned()),
            team: Some(SAMPLE_TEAM_ID.to_owned()),
            session_id: Some("sess-02".to_owned()),
            path: Some("/v1/chat/completions".to_owned()),
            status: Some(429),
            outcome: Some("Rate limited".to_owned()),
            duration_ms: Some(18),
            ttft_ms: None,
            input_tokens: Some(420),
            cached_tokens: None,
            output_tokens: Some(0),
            spend_micros: Some(4_200),
            estimated_charge: true,
            served_by_plan: false,
            upstream_model: Some("claude-sonnet-5-5-20261101".to_owned()),
            client: Some("OpenAI/Python 1.54.0".to_owned()),
            account: Some(SAMPLE_ACCOUNT_ID.to_owned()),
            decisions: vec!["Refused request: engineering RPM cap reached".to_owned()],
        },
    )
}

pub fn capture_restored_detail() -> RequestCaptureDetailData {
    RequestCaptureDetailData {
        summary: RequestCaptureSummaryData {
            request_id: SAMPLE_ARCHIVED_REQUEST_ID.to_owned(),
            team: "product".to_owned(),
            key: "vk-91c2d07e5ab36f40".to_owned(),
            user_id: Some("marie".to_owned()),
            model: "claude-sonnet-5-5".to_owned(),
            path: "/v1/chat/completions".to_owned(),
            session_id: Some("sess-01".to_owned()),
            conversation_id: Some(SAMPLE_CONVERSATION_ID.to_owned()),
            status: 200,
            captured_at: ts(-900),
            archive_at: ts(604_800),
            prune_at: ts(2_592_000),
            archived: false,
            stored_bytes: 512,
        },
        content: Some(RequestCaptureContentData {
            request: RequestCaptureBodyData {
                data: r#"{"model":"claude-sonnet-5-5","messages":[{"role":"user","content":"List remaining budget headroom for Product."}]}"#.to_owned(),
                base64: false,
                total_bytes: 112,
                offset: 0,
                next_offset: None,
                truncated: false,
                note: None,
            },
            response: RequestCaptureBodyData {
                data: r#"{"choices":[{"message":{"role":"assistant","content":"Product has spent $3.10 of its $50.00 monthly budget."}}]}"#.to_owned(),
                base64: false,
                total_bytes: 114,
                offset: 0,
                next_offset: None,
                truncated: false,
                note: None,
            },
        }),
    }
}

pub fn provider_connection_ok() -> ProviderConnectionTestData {
    ProviderConnectionTestData::Connected
}

pub fn empty_pool() -> SubscriptionPoolData {
    record(
        SAMPLE_EMPTY_POOL_ID,
        1,
        SubscriptionPoolConfigData {
            name: Some("Claude Pro (Empty)".to_owned()),
            provider: "claude-subscription".to_owned(),
            plan: SubscriptionPlan::Pro,
            members: Vec::new(),
            strategy: PoolStrategy::MostRemaining,
            reserve_percent: 10,
            stale: StaleQuotaPolicy::Exclude,
            affinity: false,
            fallback: None,
            max_age_seconds: 1_800,
        },
    )
}

pub fn empty_pool_preview() -> PoolPreviewData {
    PoolPreviewData {
        account: None,
        metered: false,
        decisions: vec!["No accounts configured in pool claude-pro-empty".to_owned()],
    }
}

pub fn playground_chat_json() -> Value {
    json!({
        "id": "chatcmpl-fixture-01",
        "object": "chat.completion",
        "model": "claude-opus-5-5",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "Gateway status is healthy:\n\n- **Pool headroom:** 64% remaining on `claude-max-20x`\n- **Active keys:** 2 active, 1 disabled"
            },
            "finish_reason": "stop"
        }]
    })
}

pub fn playground_chat_sse() -> String {
    concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Streamed reply: \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"all gateway pools are healthy and ready.\"}}]}\n\n",
        "data: [DONE]\n\n",
    )
    .to_owned()
}
