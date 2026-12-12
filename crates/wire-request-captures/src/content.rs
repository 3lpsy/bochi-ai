use crate::RequestCaptureSummaryData;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureDetailData {
    pub summary: RequestCaptureSummaryData,
    pub content: Option<RequestCaptureContentData>,
}
impl bochi_ai_wire_meta::ResponsableData for RequestCaptureDetailData {}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureContentData {
    pub request: RequestCaptureBodyData,
    pub response: RequestCaptureBodyData,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestCaptureBodyData {
    pub data: String,
    pub base64: bool,
    pub total_bytes: u64,
    pub offset: u64,
    pub next_offset: Option<u64>,
    pub truncated: bool,
    pub note: Option<String>,
}

impl bochi_ai_wire_meta::ResponsableData for RequestCaptureBodyData {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureBodySide {
    Request,
    Response,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RequestCaptureBodyPageParams {
    pub offset: u64,
}
