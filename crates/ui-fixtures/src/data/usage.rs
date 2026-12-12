use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_usage::{
    DailyUsageData, RecentRequestData, RequestLogDetailData, RequestLogListData,
    RequestLogSummaryData, RequestLogTotalsData, SpendEntryData, SpendReportData,
    TrafficBucketData, TrafficOverviewData, UsageReportData,
};

use super::common::{date, record, ts};
use super::directory::SAMPLE_TEAM_ID;
use super::keys::SAMPLE_KEY_ID;
use super::models::SAMPLE_MODEL_ID;
use super::subscriptions::SAMPLE_ACCOUNT_ID;

pub const SAMPLE_REQUEST_ID: &str = "req-20261205-001";

pub fn overview() -> TrafficOverviewData {
    TrafficOverviewData {
        requests: 1_284,
        successful: 1_267,
        input_tokens: 4_100_000,
        output_tokens: 612_000,
        spend_micros: 51_480_000,
        accounts: 3,
        bucket_minutes: 60,
        history: vec![
            TrafficBucketData {
                start: ts(-10_800),
                requests: 380,
                successful: 375,
            },
            TrafficBucketData {
                start: ts(-7_200),
                requests: 440,
                successful: 436,
            },
            TrafficBucketData {
                start: ts(-3_600),
                requests: 464,
                successful: 456,
            },
        ],
        recent_requests: vec![
            RecentRequestData {
                request_id: SAMPLE_REQUEST_ID.to_owned(),
                model: Some(SAMPLE_MODEL_ID.to_owned()),
                key_id: Some(SAMPLE_KEY_ID.to_owned()),
                outcome: Some("ok".to_owned()),
            },
            RecentRequestData {
                request_id: "req-20261205-002".to_owned(),
                model: Some("claude-sonnet-5-5".to_owned()),
                key_id: Some("vk-91c2d07e5ab36f40".to_owned()),
                outcome: Some("ok".to_owned()),
            },
        ],
    }
}

pub fn usage_report() -> UsageReportData {
    UsageReportData {
        rows: vec![
            DailyUsageData {
                date: date(2026, 12, 4),
                team: SAMPLE_TEAM_ID.to_owned(),
                key: SAMPLE_KEY_ID.to_owned(),
                model: SAMPLE_MODEL_ID.to_owned(),
                requests: 412,
                successful: 408,
                input_tokens: 1_900_000,
                cached_tokens: 640_000,
                output_tokens: 280_000,
                spend_micros: 0,
                plan_requests: 408,
            },
            DailyUsageData {
                date: date(2026, 12, 5),
                team: "product".to_owned(),
                key: "vk-91c2d07e5ab36f40".to_owned(),
                model: "claude-sonnet-5-5".to_owned(),
                requests: 194,
                successful: 192,
                input_tokens: 820_000,
                cached_tokens: 120_000,
                output_tokens: 145_000,
                spend_micros: 3_100_000,
                plan_requests: 0,
            },
        ],
    }
}

pub fn spend_report() -> SpendReportData {
    SpendReportData {
        items: vec![SpendEntryData {
            request_id: SAMPLE_REQUEST_ID.to_owned(),
            key_id: Some(SAMPLE_KEY_ID.to_owned()),
            team_id: Some(SAMPLE_TEAM_ID.to_owned()),
            model: Some(SAMPLE_MODEL_ID.to_owned()),
            status: Some(200),
            created_at: Some(ts(-240).to_rfc3339()),
            session_id: Some("sess-01".to_owned()),
            total_tokens: 3_420,
            spend_micros: 0,
            input_tokens: Some(2_800),
            output_tokens: Some(620),
            cached_tokens: Some(1_100),
        }],
        total: 1,
        page: 1,
        page_size: 50,
    }
}

pub fn request_logs() -> RequestLogListData {
    RequestLogListData {
        items: vec![
            RequestLogSummaryData {
                request_id: SAMPLE_REQUEST_ID.to_owned(),
                created_at: Some(ts(-240)),
                model: Some(SAMPLE_MODEL_ID.to_owned()),
                status: Some(200),
                duration_ms: Some(1_420),
                team: Some(SAMPLE_TEAM_ID.to_owned()),
                key: Some(SAMPLE_KEY_ID.to_owned()),
                outcome: Some("ok".to_owned()),
                input_tokens: Some(2_800),
                output_tokens: Some(620),
                spend_micros: Some(0),
                served_by_plan: true,
            },
            RequestLogSummaryData {
                request_id: "req-20261205-002".to_owned(),
                created_at: Some(ts(-900)),
                model: Some("claude-sonnet-5-5".to_owned()),
                status: Some(200),
                duration_ms: Some(980),
                team: Some("product".to_owned()),
                key: Some("vk-91c2d07e5ab36f40".to_owned()),
                outcome: Some("ok".to_owned()),
                input_tokens: Some(1_500),
                output_tokens: Some(410),
                spend_micros: Some(7_100),
                served_by_plan: false,
            },
        ],
        total: 2,
        page: 1,
        page_size: 50,
        totals: RequestLogTotalsData {
            input_tokens: 4_300,
            output_tokens: 1_030,
            spend_micros: 7_100,
            plan_requests: 1,
        },
    }
}

pub fn request_detail() -> RecordData<RequestLogDetailData> {
    record(
        SAMPLE_REQUEST_ID,
        1,
        RequestLogDetailData {
            created_at: Some(ts(-240)),
            model: Some(SAMPLE_MODEL_ID.to_owned()),
            key: Some(SAMPLE_KEY_ID.to_owned()),
            team: Some(SAMPLE_TEAM_ID.to_owned()),
            session_id: Some("sess-01".to_owned()),
            path: Some("/v1/chat/completions".to_owned()),
            status: Some(200),
            outcome: Some("ok".to_owned()),
            duration_ms: Some(1_420),
            ttft_ms: Some(310),
            input_tokens: Some(2_800),
            cached_tokens: Some(1_100),
            output_tokens: Some(620),
            spend_micros: Some(0),
            estimated_charge: false,
            served_by_plan: true,
            upstream_model: Some(SAMPLE_MODEL_ID.to_owned()),
            client: Some("OpenAI/Python 1.54.0".to_owned()),
            account: Some(SAMPLE_ACCOUNT_ID.to_owned()),
            decisions: vec!["Selected claude-max-ada from pool claude-max-20x".to_owned()],
        },
    )
}

pub fn request_detail_second() -> RecordData<RequestLogDetailData> {
    record(
        "req-20261205-002",
        1,
        RequestLogDetailData {
            created_at: Some(ts(-900)),
            model: Some("claude-sonnet-5-5".to_owned()),
            key: Some("vk-91c2d07e5ab36f40".to_owned()),
            team: Some("product".to_owned()),
            session_id: Some("sess-01".to_owned()),
            path: Some("/v1/chat/completions".to_owned()),
            status: Some(200),
            outcome: Some("ok".to_owned()),
            duration_ms: Some(980),
            ttft_ms: Some(240),
            input_tokens: Some(1_500),
            cached_tokens: Some(300),
            output_tokens: Some(410),
            spend_micros: Some(7_100),
            estimated_charge: false,
            served_by_plan: false,
            upstream_model: Some("claude-sonnet-5-5".to_owned()),
            client: Some("OpenAI/Python 1.54.0".to_owned()),
            account: None,
            decisions: vec!["Routed directly to provider anthropic".to_owned()],
        },
    )
}
