use super::support::database;
use bochi_ai_queries::{DirectoryFilter, DirectoryKind, budget_scopes, directory};
use serde_json::json;

#[tokio::test]
async fn directory_pages_filter_by_budget_and_service_state() {
    let (_dir, store) = database().await;
    for (id, budget, blocked) in [
        ("east", Some("research"), Some(true)),
        ("west", Some("research"), None),
        ("north", None, Some(false)),
    ] {
        let data = json!({"team_id":id,"budget_id":budget,"blocked":blocked});
        store.put("teams", id, data, None).await.unwrap();
    }
    for (id, revoked) in [("vk-live", false), ("vk-gone", true)] {
        let data = json!({"id":id,"team_id":"west","budget_id":"research","revoked":revoked});
        store.put("keys", id, data, None).await.unwrap();
    }
    let page = |budget_id, active| DirectoryFilter {
        budget_id,
        active,
        ..Default::default()
    };
    let ids = |page: bochi_ai_queries::DirectoryPage| {
        page.records.into_iter().map(|r| r.id).collect::<Vec<_>>()
    };
    let db = store.db();
    let active = directory(db, DirectoryKind::Teams, page(None, Some(true)), 1, 10);
    assert_eq!(ids(active.await.unwrap()), ["north", "west"]);
    let archived = directory(db, DirectoryKind::Teams, page(None, Some(false)), 1, 10);
    assert_eq!(ids(archived.await.unwrap()), ["east"]);
    let capped = directory(
        db,
        DirectoryKind::Teams,
        page(Some("research"), None),
        1,
        10,
    );
    assert_eq!(ids(capped.await.unwrap()), ["east", "west"]);
    let mut scopes = budget_scopes(db, &["research", "other"]).await.unwrap();
    scopes.sort_by(|a, b| a.id.cmp(&b.id));
    let found: Vec<_> = scopes.iter().map(|s| (s.kind, s.id.as_str())).collect();
    assert_eq!(
        found,
        [
            (DirectoryKind::Teams, "east"),
            (DirectoryKind::Keys, "vk-live"),
            (DirectoryKind::Teams, "west")
        ]
    );
    assert!(budget_scopes(db, &[]).await.unwrap().is_empty());
}

#[tokio::test]
async fn key_status_handles_missing_boolean_fields_and_last_used_batches_keys() {
    let (_dir, store) = database().await;
    store
        .put(
            "keys",
            "vk-minimal",
            json!({"id":"vk-minimal","team_id":"west"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "keys",
            "vk-disabled",
            json!({"id":"vk-disabled","team_id":"west","blocked":true}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "keys",
            "vk-revoked",
            json!({"id":"vk-revoked","team_id":"west","revoked":true}),
            None,
        )
        .await
        .unwrap();
    let db = store.db();
    let now = "2026-08-04T00:00:00Z";
    let active = directory(
        db,
        DirectoryKind::Keys,
        DirectoryFilter {
            key_status: Some((bochi_ai_wire_keys::KeyStatus::Active, now)),
            ..Default::default()
        },
        1,
        10,
    )
    .await
    .unwrap();
    assert_eq!(
        active
            .records
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["vk-minimal"]
    );
    let disabled = directory(
        db,
        DirectoryKind::Keys,
        DirectoryFilter {
            key_status: Some((bochi_ai_wire_keys::KeyStatus::Disabled, now)),
            ..Default::default()
        },
        1,
        10,
    )
    .await
    .unwrap();
    assert_eq!(
        disabled
            .records
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["vk-disabled"]
    );
    for (id, key, stamp) in [
        ("r1", "vk-minimal", "2026-08-04T00:00:00Z"),
        ("r2", "vk-minimal", "2026-08-04T01:30:00-02:00"),
        ("r3", "vk-disabled", "2026-08-03T12:00:00Z"),
    ] {
        store
            .put(
                "requests",
                id,
                json!({"key": key, "created_at": stamp}),
                None,
            )
            .await
            .unwrap();
    }
    let activity = bochi_ai_queries::last_used(db, &["vk-minimal", "vk-disabled", "vk-revoked"])
        .await
        .unwrap();
    assert_eq!(activity.len(), 2);
    assert_eq!(
        activity["vk-minimal"].to_rfc3339(),
        "2026-08-04T03:30:00+00:00"
    );
    assert_eq!(
        activity["vk-disabled"].to_rfc3339(),
        "2026-08-03T12:00:00+00:00"
    );
}
