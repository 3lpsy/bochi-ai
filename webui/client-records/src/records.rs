use bochi_ai_webui_client::{ApiError, get, get_with_params, segment};
use bochi_ai_wire_meta::{RecordListParams, ResponsableData};

/// Every record of a collection the typed modules do not cover, such as `budget_alerts`.
pub async fn records(kind: &str) -> Result<Vec<bochi_ai_wire_meta::RecordData>, ApiError> {
    get(&format!("/api/admin/records/{}", segment(kind))).await
}

// Select controls need the complete set, including installations with more than one API page.
pub(crate) async fn choices<T: ResponsableData>(path: &str) -> Result<Vec<T>, ApiError> {
    let mut result = Vec::new();
    let mut params = RecordListParams {
        limit: Some(1000),
        ..Default::default()
    };
    loop {
        let page: Vec<T> = get_with_params(path, &params).await?;
        let count = page.len();
        result.extend(page);
        if count < 1000 {
            return Ok(result);
        }
        params.offset += count as u64;
    }
}
