use bochi_ai_record_store::{RecordStore, StoreError};
use bochi_ai_wire_request_captures::CaptureBodySide;
use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use std::{
    io::{Read, Write},
    sync::Arc,
};
use tokio::sync::{Semaphore, SemaphorePermit};

pub(super) const CHUNK: usize = 256 * 1024;
static CAPTURE: Semaphore = Semaphore::const_new(2);
static ADMIN: Semaphore = Semaphore::const_new(2);
static MAINTENANCE: Semaphore = Semaphore::const_new(1);
pub(super) type Worker = Arc<SemaphorePermit<'static>>;

pub(super) enum Lane {
    Capture,
    Admin,
    Maintenance,
}
impl Lane {
    pub async fn enter(self) -> Result<Worker, StoreError> {
        let slots = match self {
            Self::Capture => &CAPTURE,
            Self::Admin => &ADMIN,
            Self::Maintenance => &MAINTENANCE,
        };
        slots
            .acquire()
            .await
            .map(Arc::new)
            .map_err(|_| StoreError::Database)
    }
}
pub(super) async fn blocking<T: Send + 'static>(
    worker: &Worker,
    operation: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    let permit = Arc::clone(worker);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        operation()
    })
    .await
    .map_err(|_| StoreError::Database)?
}

pub(super) fn side_id(side: CaptureBodySide) -> i32 {
    match side {
        CaptureBodySide::Request => 0,
        CaptureBodySide::Response => 1,
    }
}

pub(super) fn owner(
    request: &str,
    team: &str,
    key: &str,
    model: &str,
    user: Option<&str>,
    session: Option<&str>,
) -> String {
    serde_json::to_string(&(request, team, key, model, user, session))
        .expect("string tuple serializes")
}

pub(super) fn row_owner(row: &bochi_ai_orm::request_capture::Model) -> String {
    owner(
        &row.request_id,
        &row.team,
        &row.key,
        &row.model,
        row.user_id.as_deref(),
        row.session_id.as_deref(),
    )
}

#[derive(Clone)]
pub(super) struct BlobKey {
    pub owner: String,
    pub generation: String,
    pub archived: bool,
}
impl BlobKey {
    fn context(&self, side: CaptureBodySide, part: i64) -> String {
        format!(
            "request-capture:v2:{}:{}:{}:{}:{part}",
            self.owner,
            self.generation,
            self.archived,
            side_id(side)
        )
    }
    pub fn seal(
        &self,
        store: &RecordStore,
        side: CaptureBodySide,
        part: i64,
        mut bytes: Vec<u8>,
    ) -> Result<Vec<u8>, StoreError> {
        if self.archived {
            let mut writer = DeflateEncoder::new(Vec::new(), Compression::default());
            writer.write_all(&bytes).map_err(|_| StoreError::Database)?;
            bytes = writer.finish().map_err(|_| StoreError::Database)?;
        }
        store.seal_bytes(&self.context(side, part), bytes)
    }
    pub fn open(
        &self,
        store: &RecordStore,
        side: CaptureBodySide,
        part: i64,
        blob: Vec<u8>,
        expected: usize,
    ) -> Result<Vec<u8>, StoreError> {
        let mut bytes = store.open_bytes(&self.context(side, part), blob)?;
        if self.archived {
            let mut plain = Vec::with_capacity(expected);
            DeflateDecoder::new(&bytes[..])
                .take(expected as u64 + 1)
                .read_to_end(&mut plain)
                .map_err(|_| StoreError::Crypto)?;
            bytes = plain;
        }
        if bytes.len() != expected {
            return Err(StoreError::Crypto);
        }
        Ok(bytes)
    }
}
