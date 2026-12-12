use super::support::database;
use bochi_ai_queries::{
    Expiry, History, evict_oldest_expiring, expire, prune_before, prune_settled_reservations,
    unsettled,
};
use chrono::{TimeZone, Utc};
use serde_json::json;

#[tokio::test]
async fn maintenance_leaves_other_collections_and_the_boundary_instant_intact() {
    let (_dir, store) = database().await;
    let shared = "2026-01-01/shared";
    for (kind, data) in [
        (
            "requests",
            json!({"created_at":"2026-01-01T23:00:00-05:00"}),
        ),
        ("usage", json!({"date":"2026-01-01"})),
        ("sessions", json!({"expires":60})),
        ("oidc_pending", json!({"expires":60})),
        ("response_history", json!({"expires":120})),
    ] {
        store.put(kind, shared, data, None).await.unwrap();
    }
    store
        .put(
            "usage",
            "2026-01-02/shared",
            json!({"date":"2026-01-02"}),
            None,
        )
        .await
        .unwrap();
    let cutoff = "2026-01-02".parse().unwrap();
    prune_before(store.db(), History::DailyUsage, cutoff)
        .await
        .unwrap();
    prune_before(store.db(), History::Request, cutoff)
        .await
        .unwrap();
    expire(store.db(), Expiry::PendingLogin, 60).await.unwrap();
    expire(store.db(), Expiry::Response, 60).await.unwrap();
    for kind in ["usage", "oidc_pending"] {
        assert!(store.get(kind, shared).await.unwrap().is_none());
    }
    assert!(
        store
            .get("usage", "2026-01-02/shared")
            .await
            .unwrap()
            .is_some()
    );
    for kind in ["requests", "sessions", "response_history"] {
        assert!(store.get(kind, shared).await.unwrap().is_some());
    }
    for (id, value) in [("a", None), ("b", Some(0)), ("c", None)] {
        store
            .put("reservations", id, json!({"settled":value}), None)
            .await
            .unwrap();
    }
    let first = unsettled(store.db(), None, 1).await.unwrap();
    store
        .put(
            "reservations",
            "a",
            json!({"settled":0}),
            Some(first[0].version),
        )
        .await
        .unwrap();
    let next = unsettled(store.db(), Some(&first[0].id), 1).await.unwrap();
    assert_eq!(next[0].id, "c");
}

#[tokio::test]
async fn settled_reservations_and_excess_pending_logins_are_pruned() {
    let (_dir, store) = database().await;
    let cutoff = Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
    for (id, data) in [
        (
            "old-settled",
            json!({"created_at":"2026-12-07T10:00:00Z","settled":50}),
        ),
        ("legacy-settled", json!({"settled":10})),
        (
            "recent-settled",
            json!({"created_at":"2026-12-08T12:30:00Z","settled":50}),
        ),
        (
            "old-unsettled",
            json!({"created_at":"2026-12-07T10:00:00Z","settled":null}),
        ),
    ] {
        store.put("reservations", id, data, None).await.unwrap();
    }
    let pruned = prune_settled_reservations(store.db(), cutoff)
        .await
        .unwrap();
    assert_eq!(pruned, 2);
    assert!(
        store
            .get("reservations", "old-settled")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get("reservations", "legacy-settled")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get("reservations", "recent-settled")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .get("reservations", "old-unsettled")
            .await
            .unwrap()
            .is_some()
    );

    for (id, expires) in [("p1", 100), ("p2", 200), ("p3", 300), ("p4", 400)] {
        store
            .put("oidc_pending", id, json!({"expires": expires}), None)
            .await
            .unwrap();
    }
    let evicted = evict_oldest_expiring(store.db(), Expiry::PendingLogin, 2)
        .await
        .unwrap();
    assert_eq!(evicted, 2);
    assert!(store.get("oidc_pending", "p1").await.unwrap().is_none());
    assert!(store.get("oidc_pending", "p2").await.unwrap().is_none());
    assert!(store.get("oidc_pending", "p3").await.unwrap().is_some());
    assert!(store.get("oidc_pending", "p4").await.unwrap().is_some());
}
