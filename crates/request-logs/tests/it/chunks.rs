use super::support::{capture, database, enable, model};
use bochi_ai_orm::{capture_chunk, request_capture as row};
use bochi_ai_request_logs::{
    CaptureContent, CaptureMeta, body_page, detail, list, maintain, policy, restore, save, stats,
    tighten_in,
};
use bochi_ai_wire_request_captures::{CaptureBodySide, RequestCaptureSearchData};
use chrono::Utc;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, sea_query::Expr};
use std::io::{self, Cursor, Read};

fn meta(id: &str) -> CaptureMeta<'_> {
    CaptureMeta {
        request_id: id,
        team: "team",
        key: "key",
        session_id: Some("thread"),
        model: "model",
        user_id: None,
        path: "/v1/responses",
        status: 200,
    }
}
fn source(request: impl Read + Send + 'static, response: &[u8]) -> CaptureContent {
    CaptureContent {
        request: Box::new(request),
        response: Box::new(Cursor::new(response.to_vec())),
        request_truncated: false,
        response_truncated: false,
        request_note: None,
        response_note: None,
    }
}
const CHUNK: u64 = 256 * 1024;

#[tokio::test]
async fn complete_large_stream_survives_paging_archiving_and_overlapping_requests() {
    let (_dir, store) = database().await;
    enable(&store).await;
    let earlier = policy(&store, &model()).await.unwrap().unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let later = policy(&store, &model()).await.unwrap().unwrap();
    let request = io::repeat(b'x')
        .take(CHUNK - 1)
        .chain(Cursor::new("🌱trail"))
        .chain(io::repeat(b'z').take(16 * 1024 * 1024))
        .chain(Cursor::new("proof at end"));
    let (small, large) = tokio::join!(
        save(
            &store,
            later,
            meta("later"),
            source(Cursor::new("small"), b"reply")
        ),
        save(
            &store,
            earlier,
            meta("early"),
            source(request, &[0xff, 0xfe])
        ),
    );
    small.unwrap();
    large.unwrap();
    let conversation = RequestCaptureSearchData {
        team: Some("team".into()),
        key: Some("key".into()),
        session_id: Some("thread".into()),
        limit: 1,
        ..Default::default()
    };
    let page = list(&store, &conversation).await.unwrap();
    assert_eq!(page.items[0].request_id, "later");
    let previous = list(
        &store,
        &RequestCaptureSearchData {
            before: page.next,
            ..conversation
        },
    )
    .await
    .unwrap();
    assert_eq!(previous.items[0].request_id, "early");
    let first = detail(&store, "early")
        .await
        .unwrap()
        .unwrap()
        .content
        .unwrap();
    assert!(!first.request.truncated && !first.request.base64);
    assert_eq!(first.request.next_offset, Some(CHUNK - 1));
    assert_eq!(first.response.data, "//4=");
    let second = body_page(&store, "early", CaptureBodySide::Request, CHUNK - 1)
        .await
        .unwrap()
        .unwrap();
    assert!(second.data.starts_with("🌱trail"));
    let tail = body_page(
        &store,
        "early",
        CaptureBodySide::Request,
        first.request.total_bytes - 12,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(tail.data, "proof at end");
    let q = RequestCaptureSearchData {
        search: "x🌱trail".into(),
        ..Default::default()
    };
    assert_eq!(list(&store, &q).await.unwrap().items[0].request_id, "early");
    row::Entity::update_many()
        .filter(row::Column::RequestId.eq("early"))
        .col_expr(
            row::Column::ArchiveAt,
            Expr::value(Utc::now().timestamp_millis() - 1),
        )
        .exec(store.db())
        .await
        .unwrap();
    maintain(&store).await.unwrap();
    let counts = stats(&store).await.unwrap();
    assert_eq!(counts.staging_bytes, 0);
    assert!(counts.archived_bytes < first.request.total_bytes / 10);
    assert!(
        body_page(&store, "early", CaptureBodySide::Request, 0)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(list(&store, &q).await.unwrap().items.len(), 1);
    let restored = restore(&store, "early")
        .await
        .unwrap()
        .unwrap()
        .content
        .unwrap();
    assert_eq!(restored.request.total_bytes, first.request.total_bytes);
    assert_eq!(restored.response.data, first.response.data);
}

struct Broken;
impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("interrupted fixture"))
    }
}

#[tokio::test]
async fn failed_reader_never_publishes_a_partial_capture_and_events_remain_searchable() {
    let (_dir, store) = database().await;
    enable(&store).await;
    let p = policy(&store, &model()).await.unwrap().unwrap();
    let input = io::repeat(b'x').take(CHUNK).chain(Broken);
    assert!(
        save(&store, p, meta("broken"), source(input, b""))
            .await
            .is_err()
    );
    assert!(
        list(&store, &RequestCaptureSearchData::default())
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        capture_chunk::Entity::find()
            .all(store.db())
            .await
            .unwrap()
            .is_empty()
    );
    let events=b"data: {\"type\":\"response.output_text.delta\",\"delta\":\"north\"}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"ern shore\"}\n";
    save(
        &store,
        p,
        meta("stream"),
        source(Cursor::new("prompt"), events),
    )
    .await
    .unwrap();
    let result = list(
        &store,
        &RequestCaptureSearchData {
            search: "Northern shore".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(result.items[0].request_id, "stream");
}

#[tokio::test]
async fn tightening_existing_captures_never_extends_their_deadlines() {
    let (_dir, store) = database().await;
    enable(&store).await;
    capture(&store, "saved", "team", "key", "hello").await;
    let tx = store.begin_write().await.unwrap();
    tighten_in(&tx, Some("assistant"), 1, 3).await.unwrap();
    tighten_in(&tx, None, 7, 30).await.unwrap();
    tx.commit().await.unwrap();
    let entry = detail(&store, "saved").await.unwrap().unwrap().summary;
    assert_eq!((entry.archive_at - entry.captured_at).num_days(), 1);
    assert_eq!((entry.prune_at - entry.captured_at).num_days(), 3);
}

#[tokio::test]
async fn oversized_event_strings_decode_escapes_and_join_the_following_delta() {
    let (_dir, store) = database().await;
    enable(&store).await;
    let policy = policy(&store, &model()).await.unwrap().unwrap();
    let mut event = br#"data: {"type":"response.output_text.delta","delta":""#.to_vec();
    event.extend(std::iter::repeat_n(b'x', CHUNK as usize + 5));
    event.extend_from_slice(
        br#"an\u0063hor"}
data: {"type":"response.output_text.delta","delta":" point"}
"#,
    );
    save(
        &store,
        policy,
        meta("large-event"),
        source(Cursor::new(""), &event),
    )
    .await
    .unwrap();
    let matches = list(
        &store,
        &RequestCaptureSearchData {
            search: "anchor point".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(matches.items[0].request_id, "large-event");

    row::Entity::update_many()
        .filter(row::Column::RequestId.eq("large-event"))
        .col_expr(row::Column::Team, Expr::value("different"))
        .exec(store.db())
        .await
        .unwrap();
    assert!(
        body_page(&store, "large-event", CaptureBodySide::Response, 0)
            .await
            .is_err()
    );
}
