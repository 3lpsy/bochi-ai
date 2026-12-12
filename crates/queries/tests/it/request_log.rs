use super::support::database;
use bochi_ai_queries::request_logs;
use bochi_ai_wire_usage::{RequestLogListParams, RequestOutcomeFilter};
use serde_json::json;

#[tokio::test]
async fn request_history_orders_by_time_and_filters_before_paging() {
    let (_dir, store) = database().await;
    for (id, time, route, team, outcome) in [
        (
            "z-old",
            "2026-08-01T06:00:00Z",
            "/v1/audio",
            "lab",
            "Allowed",
        ),
        (
            "a-new",
            "2026-08-01T11:00:00+03:00",
            "/v1/one%_entry",
            "lab",
            "Model denied",
        ),
        (
            "b-tie",
            "2026-08-01T08:00:00Z",
            "/v1/oneABentry",
            "east",
            "Succeeded",
        ),
    ] {
        let row = json!({"created_at":time,"path":route,"team":team,"outcome":outcome,"status":200,"decisions":["route"],"model":format!("{team}-model"),"key":format!("vk-{id}"),"account":format!("acct-{team}"),"input_tokens":12,"spend_micros":40,"served_by_plan":team == "east"});
        store.put("requests", id, row, None).await.unwrap();
    }
    let mut params = RequestLogListParams {
        page_size: 1,
        ..Default::default()
    };
    let first = request_logs(store.db(), &params).await.unwrap();
    assert_eq!(first.total, 3);
    assert_eq!(first.items[0].request_id, "b-tie");
    // Totals cover every match, not the one-row page; output tokens are absent in these rows.
    let sums = first.totals;
    assert_eq!((sums.input_tokens, sums.output_tokens), (36, 0));
    assert_eq!((sums.spend_micros, sums.plan_requests), (120, 1));
    params.page = 2;
    assert_eq!(
        request_logs(store.db(), &params).await.unwrap().items[0].request_id,
        "a-new"
    );
    params.page = 1;
    params.search = "ONE%_".into();
    params.team = Some("lab".into());
    params.outcome = Some(RequestOutcomeFilter::Failed);
    let filtered = request_logs(store.db(), &params).await.unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].request_id, "a-new");
    params.outcome = Some(RequestOutcomeFilter::Succeeded);
    let none = request_logs(store.db(), &params).await.unwrap();
    assert_eq!((none.total, none.totals), (0, Default::default()));
    let window = RequestLogListParams {
        model: Some("lab-model".into()),
        key: Some("vk-a-new".into()),
        since: Some("2026-08-01T08:00:00Z".parse().unwrap()),
        until: Some("2026-08-01T08:00:01Z".parse().unwrap()),
        ..Default::default()
    };
    let only = request_logs(store.db(), &window).await.unwrap();
    assert_eq!(only.total, 1, "11:00+03:00 is 08:00 UTC");
    let row = &only.items[0];
    assert_eq!(row.key.as_deref(), Some("vk-a-new"));
    assert_eq!(row.outcome.as_deref(), Some("Model denied"));
    assert_eq!((row.input_tokens, row.spend_micros), (Some(12), Some(40)));
    assert_eq!(row.created_at, window.since);
    assert!(!row.served_by_plan);
    let by_account = RequestLogListParams {
        account: Some("acct-east".into()),
        ..Default::default()
    };
    let east = &request_logs(store.db(), &by_account).await.unwrap().items[0];
    assert_eq!(east.request_id, "b-tie");
    assert!(east.served_by_plan, "a plan-served row says so in the list");
    let empty = RequestLogListParams {
        since: window.until,
        until: window.since,
        ..Default::default()
    };
    assert!(!empty.is_valid());
    let deep = RequestLogListParams {
        request_id: Some("z-old".into()),
        ..Default::default()
    };
    assert_eq!(
        request_logs(store.db(), &deep).await.unwrap().items[0].request_id,
        "z-old"
    );
}
