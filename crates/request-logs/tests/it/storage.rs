use super::support::{capture, database, enable, model};
use bochi_ai_orm::{
    capture_chunk,
    request_capture::{Column, Entity},
};
use bochi_ai_request_logs::{detail, list, maintain, policy, restore, stats, validate_override};
use bochi_ai_wire_policy::GatewaySettingsConfigData;
use bochi_ai_wire_request_captures::RequestCaptureSearchData;
use chrono::Utc;
use sea_orm::{EntityTrait, sea_query::Expr};
use serde_json::json;
use validator::Validate;

#[tokio::test]
async fn archive_replaces_ciphertext_and_restore_never_extends_pruning() {
    let (_dir, store) = database().await;
    enable(&store).await;
    let prompt = "Many foxes shelter beside a dry creek. ".repeat(4000);
    capture(&store, "one", "team", "key", &prompt).await;
    capture(&store, "one", "team", "key", "second delivery").await;
    let row = Entity::find().one(store.db()).await.unwrap().unwrap();
    let first = stats(&store).await.unwrap();
    assert_eq!(first.current_count, 1);
    let chunks = capture_chunk::Entity::find().all(store.db()).await.unwrap();
    assert_eq!(
        first.current_bytes,
        chunks.iter().map(|c| c.payload.len() as u64).sum::<u64>()
    );
    assert!(
        chunks
            .iter()
            .all(|c| c.payload.windows(9).all(|s| s != b"dry creek"))
    );
    let due = Utc::now().timestamp_millis() - 1;
    Entity::update_many()
        .col_expr(Column::ArchiveAt, Expr::value(due))
        .exec(store.db())
        .await
        .unwrap();
    maintain(&store).await.unwrap();
    let archived = stats(&store).await.unwrap();
    assert_eq!((archived.current_bytes, archived.archived_count), (0, 1));
    assert!(archived.archived_bytes < first.current_bytes / 10);
    assert!(
        detail(&store, "one")
            .await
            .unwrap()
            .unwrap()
            .content
            .is_none()
    );
    let params = RequestCaptureSearchData {
        search: "dry creek".into(),
        archived: Some(true),
        ..Default::default()
    };
    assert_eq!(list(&store, &params).await.unwrap().items.len(), 1);
    let (restored, concurrent) = tokio::join!(restore(&store, "one"), restore(&store, "one"));
    let restored = restored.unwrap().unwrap();
    let concurrent = concurrent.unwrap().unwrap();
    assert_eq!(restored.summary.archive_at, concurrent.summary.archive_at);
    assert_eq!(restored.summary.prune_at.timestamp_millis(), row.prune_at);
    assert!(
        (restored.summary.archive_at.timestamp_millis()
            - Utc::now().timestamp_millis()
            - 172_800_000)
            .abs()
            < 60000
    );
    let bodies = restored.content.unwrap();
    assert_eq!(bodies.request.data, prompt);
    assert!(!bodies.request.base64);
    assert_eq!(bodies.response.data, "//4=");
    assert!(bodies.response.base64 && bodies.response.truncated);
    assert_eq!(bodies.response.note.as_deref(), Some("Partial response"));
    assert_eq!(
        stats(&store).await.unwrap().current_bytes,
        first.current_bytes
    );

    Entity::update_many()
        .col_expr(Column::ArchiveAt, Expr::value(due))
        .exec(store.db())
        .await
        .unwrap();
    assert!(
        detail(&store, "one")
            .await
            .unwrap()
            .unwrap()
            .summary
            .archived
    );
    Entity::update_many()
        .col_expr(Column::PruneAt, Expr::value(due))
        .exec(store.db())
        .await
        .unwrap();
    assert!(restore(&store, "one").await.unwrap().is_none());
    assert!(list(&store, &params).await.unwrap().items.is_empty());
    maintain(&store).await.unwrap();
    assert!(
        Entity::find_by_id(row.id)
            .one(store.db())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn content_search_cursor_and_conversation_scope() {
    let (_dir, store) = database().await;
    enable(&store).await;
    capture(&store, "oldest", "team", "key", "frozen lake").await;
    for i in 0..64 {
        capture(&store, &format!("other-{i}"), "team", "second-key", "wind").await;
    }
    capture(&store, "other-team", "different-team", "key", "frozen lake").await;
    let mut params = RequestCaptureSearchData {
        search: "FROZEN".into(),
        model: Some("assistant".into()),
        user_id: Some("reader".into()),
        ..Default::default()
    };
    let first = list(&store, &params).await.unwrap();
    assert_eq!(first.items.len(), 1);
    params.before = Some(first.next.expect("more candidates"));
    let next = list(&store, &params).await.unwrap();
    assert_eq!(next.items[0].request_id, "oldest");
    assert!(next.next.is_none());
    let mut conversation = RequestCaptureSearchData {
        session_id: Some("thread".into()),
        ..Default::default()
    };
    assert!(list(&store, &conversation).await.is_err());
    conversation.key = Some("key".into());
    conversation.team = Some("team".into());
    let turns = list(&store, &conversation).await.unwrap();
    assert_eq!(turns.items.len(), 1);
    assert_eq!(turns.items[0].request_id, "oldest");
    let by_id = RequestCaptureSearchData {
        conversation_id: Some(turns.items[0].conversation_id.clone().unwrap()),
        search: "frozen".into(),
        ..Default::default()
    };
    let matched = list(&store, &by_id).await.unwrap();
    assert_eq!(matched.items.len(), 1);
    assert_eq!(matched.items[0].request_id, "oldest");
}

#[tokio::test]
async fn gateway_is_the_opt_in_and_bounds_model_retention() {
    let (_dir, store) = database().await;
    let mut m = model();
    m.full_request_logging = Some(true);
    assert!(policy(&store, &m).await.unwrap().is_none());
    enable(&store).await;
    m.full_request_logging = Some(false);
    assert!(policy(&store, &m).await.unwrap().is_none());
    m.full_request_prune_days = Some(13);
    assert!(validate_override(&store, store.db(), &m).await.is_err());
    m.full_request_prune_days = Some(4);
    assert!(validate_override(&store, store.db(), &m).await.is_ok());
    m.full_request_archive_days = Some(5);
    assert!(validate_override(&store, store.db(), &m).await.is_err());
    m.full_request_prune_days = None;
    m.full_request_archive_days = Some(8);
    assert!(validate_override(&store, store.db(), &m).await.is_err());
    let cfg: GatewaySettingsConfigData =
        serde_json::from_value(json!({"full_request_archive_days":5,"full_request_prune_days":4}))
            .unwrap();
    assert!(cfg.validate().is_err());
}
