use crate::retention::sweep_stale_reservations;
use bochi_ai_access::Access;
use bochi_ai_record_store::RecordStore;
use chrono::{Duration, Utc};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

async fn temp_store() -> (std::path::PathBuf, RecordStore, Access) {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("bochi-server-test-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = RecordStore::connect(&dir.join("test.sqlite"), &[7u8; 32])
        .await
        .unwrap();
    let access = Access::new(
        store.clone(),
        "bootstrap-token-that-is-at-least-32-bytes",
        "https://gateway.example",
    )
    .unwrap();
    (dir, store, access)
}

#[tokio::test]
async fn sweeper_releases_stale_unsettled_holds_and_keeps_recent_ones() {
    let (dir, store, access) = temp_store().await;
    let tx = store.begin_write().await.unwrap();
    access
        .ledger()
        .reserve_in(&tx, "stale-req", "vk-1", "team-1", 500, Default::default())
        .await
        .unwrap();
    access
        .ledger()
        .reserve_in(&tx, "fresh-req", "vk-1", "team-1", 200, Default::default())
        .await
        .unwrap();
    let mut stale = store
        .get_in(&tx, "reservations", "stale-req")
        .await
        .unwrap()
        .unwrap();
    stale.data["created_at"] = json!((Utc::now() - Duration::hours(3)).to_rfc3339());
    store
        .put_in(
            &tx,
            "reservations",
            "stale-req",
            stale.data,
            Some(stale.version),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let swept = sweep_stale_reservations(&store, &access, Utc::now() - Duration::hours(2))
        .await
        .unwrap();
    assert_eq!(swept, 1);

    let tx = store.begin_write().await.unwrap();
    let meter = access.ledger().meter_in(&tx, "key", "vk-1").await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(meter.held, 200);
    assert_eq!(meter.spent, 0);

    let stale_row = store
        .get("reservations", "stale-req")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stale_row.data["settled"], json!(0));
    let fresh_row = store
        .get("reservations", "fresh-req")
        .await
        .unwrap()
        .unwrap();
    assert!(fresh_row.data["settled"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn membership_sync_and_archived_budget_rejection_work_atomically() {
    let (dir, store, access) = temp_store().await;
    store
        .put(
            "budgets",
            "old-budget",
            json!({"budget_id":"old-budget","archived":true}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "teams",
            "team-a",
            json!({"team_id":"team-a","team_alias":"A","models":["*"],"members_with_roles":[],"blocked":false}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "teams",
            "team-b",
            json!({"team_id":"team-b","team_alias":"B","models":["*"],"members_with_roles":[],"blocked":false}),
            None,
        )
        .await
        .unwrap();

    let tx = store.begin_write().await.unwrap();
    let archived_key = serde_json::from_value(json!({
        "id": "vk-1",
        "key_alias": "k1",
        "team_id": "team-a",
        "budget_id": "old-budget",
        "models": ["*"],
        "blocked": false,
        "revoked": false
    }))
    .unwrap();
    assert!(matches!(
        bochi_ai_access::key_ops::ensure_owner(&access, &tx, &archived_key).await,
        Err(bochi_ai_access::AccessError::Invalid("archived budget"))
    ));

    let valid_key = serde_json::from_value(json!({
        "id": "vk-2",
        "key_alias": "k2",
        "team_id": "team-a",
        "user_id": "ops@east",
        "models": ["*"],
        "blocked": false,
        "revoked": false
    }))
    .unwrap();
    bochi_ai_access::key_ops::ensure_owner(&access, &tx, &valid_key)
        .await
        .unwrap();
    let team_a = store.get_in(&tx, "teams", "team-a").await.unwrap().unwrap();
    assert_eq!(
        team_a.data["members_with_roles"],
        json!([{"user_id":"ops@east","role":"member"}])
    );

    let moved_user = json!({
        "user_id": "ops@east",
        "user_role": "team_admin",
        "team_id": "team-b",
        "disabled": false
    });
    bochi_ai_access::sync_user_team_in(&store, &tx, "ops@east", Some("team-a"), &moved_user)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let team_a = store.get("teams", "team-a").await.unwrap().unwrap();
    assert_eq!(team_a.data["members_with_roles"], json!([]));
    let team_b = store.get("teams", "team-b").await.unwrap().unwrap();
    assert_eq!(
        team_b.data["members_with_roles"],
        json!([{"user_id":"ops@east","role":"team_admin"}])
    );
    let _ = std::fs::remove_dir_all(&dir);
}
