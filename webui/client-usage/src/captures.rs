use bochi_ai_webui_client::{ApiError, get, get_with_params, post, segment, write_json};
use bochi_ai_wire_request_captures::{
    CaptureBodySide, RequestCaptureBodyData, RequestCaptureBodyPageParams,
    RequestCaptureDetailData, RequestCaptureListData, RequestCaptureSearchData,
    RequestCaptureStorageData,
};

const PATH: &str = "/api/admin/request-captures";

pub async fn search(params: &RequestCaptureSearchData) -> Result<RequestCaptureListData, ApiError> {
    write_json("POST", &format!("{PATH}/search"), params).await
}

pub async fn stats() -> Result<RequestCaptureStorageData, ApiError> {
    get(&format!("{PATH}/stats")).await
}

pub async fn detail(id: &str) -> Result<RequestCaptureDetailData, ApiError> {
    get(&format!("{PATH}/{}", segment(id))).await
}

pub async fn restore(id: &str) -> Result<RequestCaptureDetailData, ApiError> {
    post(&format!("{PATH}/{}/restore", segment(id))).await
}

pub async fn body(
    id: &str,
    side: CaptureBodySide,
    offset: u64,
) -> Result<RequestCaptureBodyData, ApiError> {
    let side = match side {
        CaptureBodySide::Request => "request",
        CaptureBodySide::Response => "response",
    };
    get_with_params(
        &format!("{PATH}/{}/body/{side}", segment(id)),
        &RequestCaptureBodyPageParams { offset },
    )
    .await
}
