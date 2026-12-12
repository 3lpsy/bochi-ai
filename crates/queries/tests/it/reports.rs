use super::support::database;
use bochi_ai_queries::{
    DirectoryFilter, DirectoryKind, SpendFilter, UsageFilter, directory, overview, spend_report,
    usage,
};
use chrono::{Duration, TimeZone, Utc};
use serde_json::json;

#[tokio::test]
async fn out_of_order_ids_and_timezone_offsets_land_in_the_correct_traffic_and_spend_window() {
    let (_dir, store) = database().await;
    let now = Utc.with_ymd_and_hms(2026, 8, 4, 0, 10, 0).unwrap();
    for (id, stamp, team, outcome) in [
        ("z-old", "2026-08-03T16:00:00Z", "west", "Succeeded"),
        ("a-first", "2026-08-03T23:50:00Z", "west", "Succeeded"),
        (
            "a-mixed-offset",
            "2026-08-04T03:00:00+03:00",
            "west",
            "Failed",
        ),
        ("a-latest", "2026-08-04T00:09:00Z", "west", "Succeeded"),
        ("b-other", "2026-08-04T00:10:00Z", "east", "Succeeded"),
        ("a-future", "2026-08-04T00:10:01Z", "east", "Succeeded"),
    ] {
        let request = json!({
            "created_at": stamp, "team": team, "outcome": outcome, "input_tokens": 3,
            "output_tokens": 2, "spend_micros": 400, "session_id": "one"
        });
        store.put("requests", id, request, None).await.unwrap();
    }
    let summary = overview(store.db(), now, 20).await.unwrap();
    assert_eq!(
        summary
            .recent_requests
            .iter()
            .map(|r| r.request_id.as_str())
            .collect::<Vec<_>>(),
        ["b-other", "a-latest", "a-mixed-offset", "a-first", "z-old"]
    );
    assert_eq!(
        (
            summary.requests,
            summary.successful,
            summary.input_tokens,
            summary.output_tokens,
            summary.spend_micros
        ),
        (4, 3, 12, 8, 1600)
    );
    // Five-minute buckets from 23:50 through the current one at 00:10.
    assert_eq!(summary.bucket_minutes, 5);
    assert_eq!(summary.history.len(), 5);
    assert_eq!(summary.history[0].start, now - Duration::minutes(20));
    assert_eq!(summary.history[0].successful, 1);
    assert_eq!(summary.history[2].requests, 1);
    assert_eq!(summary.history[2].successful, 0);
    assert_eq!(summary.history[3].requests, 1);
    assert_eq!(summary.history[4].requests, 1);
    let f = SpendFilter {
        team: Some("west"),
        session: Some("one"),
        from: Some(now.date_naive()),
        through: Some(now.date_naive()),
        ..Default::default()
    };
    let spend = spend_report(store.db(), f, 1, 1).await.unwrap();
    assert_eq!(spend.total, 2);
    assert_eq!(spend.page_size, 1);
    assert_eq!(spend.items[0].request_id, "a-latest");
    assert_eq!(spend.items[0].total_tokens, 5);
}
#[tokio::test]
async fn daily_totals_and_directory_pages_filter_before_pagination() {
    let (_dir, store) = database().await;
    for (day, team) in [
        ("2026-08-03", "other"),
        ("2026-08-04", "west"),
        ("2026-08-06", "west"),
    ] {
        store
            .put(
                "usage",
                &format!("{day}/{team}/key/model"),
                json!({"date":day,"team":team,"key":"key","model":"model","spend_micros":78}),
                None,
            )
            .await
            .unwrap();
    }
    let f = UsageFilter {
        from: "2026-08-03".parse().unwrap(),
        through: "2026-08-04".parse().unwrap(),
        team: Some("west"),
        key: Some("key"),
        model: Some("model"),
    };
    let daily = usage(store.db(), f).await.unwrap();
    assert_eq!(daily.len(), 1);
    assert_eq!(daily[0].date.to_string(), "2026-08-04");
    assert_eq!(daily[0].cached_tokens, 0);
    for (id, team) in [("1", "east"), ("2", "west"), ("3", "west")] {
        store
            .put(
                "keys",
                id,
                json!({"id":id,"team_id":team,"user_id":"member"}),
                None,
            )
            .await
            .unwrap();
    }
    let f = DirectoryFilter {
        team_id: Some("west"),
        user_id: Some("member"),
        ..Default::default()
    };
    let page = directory(store.db(), DirectoryKind::Keys, f, 2, 1)
        .await
        .unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.records[0].id, "3");
    let rows = bochi_ai_queries::page(store.db(), "keys", 1, 1, Some("WEST"))
        .await
        .unwrap();
    assert_eq!(rows[0].id, "2");
    let records = bochi_ai_queries::page(store.db(), "keys", 1, 1, None)
        .await
        .unwrap();
    assert_eq!(records[0].id, "2");
    assert!(
        bochi_ai_queries::page(store.db(), "keys", 1, u64::MAX, None)
            .await
            .unwrap()
            .is_empty()
    );
}
