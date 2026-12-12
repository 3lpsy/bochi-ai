use crate::{
    CaptureContent, CapturePolicy,
    chunks::{self, Stage},
    codec::{Lane, Worker},
    content,
};
use bochi_ai_orm::request_capture as row;
use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_meta::{is_valid_id, validate_label};
use bochi_ai_wire_request_captures::CaptureBodySide;
use chrono::Utc;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, Set, sea_query::OnConflict};

pub(super) const DAY: i64 = 86_400_000;

pub struct CaptureMeta<'a> {
    pub request_id: &'a str,
    pub team: &'a str,
    pub key: &'a str,
    pub user_id: Option<&'a str>,
    pub model: &'a str,
    pub path: &'a str,
    pub session_id: Option<&'a str>,
    pub status: u16,
}

pub async fn save(
    store: &RecordStore,
    policy: CapturePolicy,
    meta: CaptureMeta<'_>,
    content: CaptureContent,
) -> Result<(), StoreError> {
    if ![meta.request_id, meta.team, meta.key, meta.model]
        .into_iter()
        .all(is_valid_id)
        || !meta.user_id.is_none_or(|id| validate_label(id).is_ok())
        || !meta.session_id.is_none_or(is_valid_id)
        || !(100..=599).contains(&meta.status)
        || !meta.path.starts_with('/')
        || meta.path.len() > 2048
        || meta.path.contains(['?', '#'])
        || meta.path.chars().any(char::is_control)
    {
        return Err(StoreError::Invalid);
    }
    if [&content.request_note, &content.response_note]
        .into_iter()
        .flatten()
        .any(|s| s.len() > 128 || s.chars().any(char::is_control))
    {
        return Err(StoreError::Invalid);
    }
    let now = Utc::now().timestamp_millis();
    if policy.captured_at + i64::from(policy.prune_days) * DAY <= now
        || row::Entity::find()
            .filter(row::Column::RequestId.eq(meta.request_id))
            .one(store.db())
            .await?
            .is_some()
    {
        return Ok(());
    }
    let worker = Lane::Capture.enter().await?;
    let archived = policy.captured_at + i64::from(policy.archive_days) * DAY <= now;
    let owner = crate::codec::owner(
        meta.request_id,
        meta.team,
        meta.key,
        meta.model,
        meta.user_id,
        meta.session_id,
    );
    let mut stage = Stage::new(store, owner, archived).await?;
    let result = publish(store, &worker, &mut stage, policy, meta, content).await;
    if !matches!(result, Ok(true)) {
        chunks::discard(store.db(), &stage.key.generation).await?;
    }
    result.map(|_| ())
}

async fn publish(
    store: &RecordStore,
    worker: &Worker,
    stage: &mut Stage,
    policy: CapturePolicy,
    meta: CaptureMeta<'_>,
    content: CaptureContent,
) -> Result<bool, StoreError> {
    let (request_bytes, request_text) = content::write(
        store,
        worker,
        stage,
        CaptureBodySide::Request,
        content.request,
    )
    .await?;
    let (response_bytes, response_text) = content::write(
        store,
        worker,
        stage,
        CaptureBodySide::Response,
        content.response,
    )
    .await?;
    let tx = store.begin_write().await?;
    let (archive, prune) = crate::policy::current_in(store, &tx, meta.model).await?;
    let archive_days = policy.archive_days.min(archive);
    let archive_at = policy.captured_at + i64::from(archive_days) * DAY;
    let prune_at = policy.captured_at + i64::from(policy.prune_days.min(prune)) * DAY;
    if prune_at <= Utc::now().timestamp_millis() {
        return Ok(false);
    }
    stage.flush_in(&tx).await?;
    let capture = row::ActiveModel {
        request_id: Set(meta.request_id.into()),
        team: Set(meta.team.into()),
        key: Set(meta.key.into()),
        user_id: Set(meta.user_id.map(str::to_owned)),
        model: Set(meta.model.into()),
        path: Set(meta.path.into()),
        session_id: Set(meta.session_id.map(str::to_owned)),
        conversation_id: Set(meta
            .session_id
            .map(|id| row::conversation_id(meta.team, meta.key, id))),
        status: Set(i32::from(meta.status)),
        captured_at: Set(policy.captured_at),
        archive_days: Set(i32::from(archive_days)),
        active_since: Set(policy.captured_at),
        archive_at: Set(archive_at),
        prune_at: Set(prune_at),
        archived: Set(stage.key.archived),
        stored_bytes: Set(stage.bytes),
        generation: Set(stage.key.generation.clone()),
        request_bytes: Set(request_bytes),
        response_bytes: Set(response_bytes),
        request_text: Set(request_text),
        response_text: Set(response_text),
        request_note: Set(content.request_note),
        response_note: Set(content.response_note),
        request_truncated: Set(content.request_truncated),
        response_truncated: Set(content.response_truncated),
        ..Default::default()
    };
    let inserted = row::Entity::insert(capture)
        .on_conflict(
            OnConflict::column(row::Column::RequestId)
                .do_nothing()
                .to_owned(),
        )
        .exec_without_returning(&tx)
        .await?;
    tx.commit().await?;
    Ok(inserted == 1)
}
