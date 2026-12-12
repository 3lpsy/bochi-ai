use bochi_ai_wire_audit::{AuditEventData, AuditEventListData};
use bochi_ai_wire_request_captures::{
    RequestCaptureBodyData, RequestCaptureContentData, RequestCaptureDetailData,
    RequestCaptureListData, RequestCaptureStorageData, RequestCaptureSummaryData,
};

use super::common::ts;
use super::directory::SAMPLE_TEAM_ID;
use super::keys::SAMPLE_KEY_ID;
use super::models::SAMPLE_MODEL_ID;
use super::usage::SAMPLE_REQUEST_ID;

pub const SAMPLE_CONVERSATION_ID: &str = "conv-20261205-01";
pub const SAMPLE_ARCHIVED_REQUEST_ID: &str = "req-20261205-002";

pub fn audit_events() -> AuditEventListData {
    AuditEventListData {
        items: vec![
            AuditEventData {
                id: 102,
                occurred_at: ts(-600).to_rfc3339(),
                operation_id: "op-102".to_owned(),
                actor: "ada".to_owned(),
                method: "PUT".to_owned(),
                route: "/api/admin/records/models/claude-opus-5-5".to_owned(),
                event: "record.updated".to_owned(),
                resource: Some("models".to_owned()),
                resource_id: Some(SAMPLE_MODEL_ID.to_owned()),
                version: Some(2),
                status: Some(200),
            },
            AuditEventData {
                id: 101,
                occurred_at: ts(-3_600).to_rfc3339(),
                operation_id: "op-101".to_owned(),
                actor: "ada".to_owned(),
                method: "POST".to_owned(),
                route: "/api/admin/keys".to_owned(),
                event: "record.created".to_owned(),
                resource: Some("keys".to_owned()),
                resource_id: Some(SAMPLE_KEY_ID.to_owned()),
                version: Some(1),
                status: Some(200),
            },
        ],
        next_cursor: None,
        total: 2,
    }
}

pub fn capture_stats() -> RequestCaptureStorageData {
    RequestCaptureStorageData {
        current_bytes: 1_240_000,
        staging_bytes: 0,
        archived_bytes: 4_820_000,
        current_count: 14,
        archived_count: 68,
    }
}

fn capture_summary() -> RequestCaptureSummaryData {
    RequestCaptureSummaryData {
        request_id: SAMPLE_REQUEST_ID.to_owned(),
        team: SAMPLE_TEAM_ID.to_owned(),
        key: SAMPLE_KEY_ID.to_owned(),
        user_id: Some("ada".to_owned()),
        model: SAMPLE_MODEL_ID.to_owned(),
        path: "/v1/chat/completions".to_owned(),
        session_id: Some("sess-01".to_owned()),
        conversation_id: Some(SAMPLE_CONVERSATION_ID.to_owned()),
        status: 200,
        captured_at: ts(-240),
        archive_at: ts(604_800),
        prune_at: ts(2_592_000),
        archived: false,
        stored_bytes: 1_024,
    }
}

fn archived_capture_summary() -> RequestCaptureSummaryData {
    RequestCaptureSummaryData {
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
        archive_at: ts(-3_600),
        prune_at: ts(2_592_000),
        archived: true,
        stored_bytes: 412,
    }
}

pub fn capture_search() -> RequestCaptureListData {
    RequestCaptureListData {
        items: vec![capture_summary(), archived_capture_summary()],
        next: None,
    }
}

pub fn capture_detail() -> RequestCaptureDetailData {
    RequestCaptureDetailData {
        summary: capture_summary(),
        content: Some(RequestCaptureContentData {
            request: RequestCaptureBodyData {
                data: r#"{"model":"claude-opus-5-5","messages":[{"role":"user","content":"Summarize gateway health and active pool headroom."}]}"#.to_owned(),
                base64: false,
                total_bytes: 118,
                offset: 0,
                next_offset: None,
                truncated: false,
                note: None,
            },
            response: RequestCaptureBodyData {
                data: r#"{"choices":[{"message":{"role":"assistant","content":"All systems nominal. Claude Max 20x pool has 64% remaining in the 5-hour window."}}]}"#.to_owned(),
                base64: false,
                total_bytes: 141,
                offset: 0,
                next_offset: None,
                truncated: false,
                note: None,
            },
        }),
    }
}

pub fn capture_archived_detail() -> RequestCaptureDetailData {
    RequestCaptureDetailData {
        summary: archived_capture_summary(),
        content: None,
    }
}
