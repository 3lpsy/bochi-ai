use super::support::{capture, database, enable};
use bochi_ai_migrations::Migrator;
use bochi_ai_request_logs::list;
use bochi_ai_wire_request_captures::RequestCaptureSearchData;
use sea_orm_migration::MigratorTrait;

#[tokio::test]
async fn upgrading_groups_retained_turns_by_team_key_and_session() {
    let (_dir, store) = database().await;
    enable(&store).await;
    for (id, team, key) in [
        ("first", "team", "key"),
        ("second", "team", "key"),
        ("other-team", "other", "key"),
        ("other-key", "team", "other"),
    ] {
        capture(&store, id, team, key, "needle").await;
    }
    let db = store.db();
    // Roll back the new index and column to leave the same rows an older gateway would have written.
    Migrator::down(db, Some(1)).await.unwrap();
    Migrator::up(db, None).await.unwrap();
    let thread = list(
        &store,
        &RequestCaptureSearchData {
            request_id: Some("first".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap()
    .items
    .pop()
    .unwrap()
    .conversation_id
    .unwrap();
    capture(&store, "third", "team", "key", "needle").await;
    let page = list(
        &store,
        &RequestCaptureSearchData {
            conversation_id: Some(thread),
            search: "needle".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let mut turns: Vec<_> = page.items.into_iter().map(|item| item.request_id).collect();
    turns.sort();
    assert_eq!(turns, ["first", "second", "third"]);
}
