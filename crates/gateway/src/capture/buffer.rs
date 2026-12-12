use super::{
    queue::{self, Job, TrySlotError},
    spool::{BLOCK, Spool},
};
use std::{
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{Semaphore, SemaphorePermit, mpsc, oneshot};

static MEMORY: Semaphore = Semaphore::const_new(128);
pub(super) const MAX_CAPTURE_BYTES: usize = 32 * 1024 * 1024;
const STREAM_SPOOL_TIMEOUT: Duration = Duration::from_secs(2);
pub(super) type Stream = Box<dyn Read + Send>;

struct Small {
    bytes: Cursor<Vec<u8>>,
    _permit: SemaphorePermit<'static>,
}
impl Read for Small {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.bytes.read(out)
    }
}
enum FileState {
    New(PathBuf),
    Open(Spool),
    Failed,
}
impl FileState {
    fn append(&mut self, bytes: &[u8]) {
        if let Self::New(path) = self {
            *self = Spool::new(path).map(Self::Open).unwrap_or(Self::Failed);
        }
        if let Self::Open(file) = self
            && file.append(bytes).is_err()
        {
            *self = Self::Failed;
        }
    }
}

pub(crate) struct Buffer {
    directory: PathBuf,
    small: Option<Small>,
    file: Option<Arc<Mutex<FileState>>>,
    prefix: Option<Box<Self>>,
    written: usize,
    stopped: bool,
    pub truncated: bool,
    pub note: Option<&'static str>,
    omitted: bool,
    appending: bool,
}

impl Buffer {
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.into(),
            small: None,
            file: None,
            prefix: None,
            written: 0,
            stopped: false,
            truncated: false,
            note: None,
            omitted: false,
            appending: false,
        }
    }

    fn cap_slice<'a>(&mut self, bytes: &'a [u8]) -> Option<&'a [u8]> {
        if bytes.is_empty() || self.omitted || self.stopped {
            return None;
        }
        if self.written >= MAX_CAPTURE_BYTES {
            self.stopped = true;
            self.truncated = true;
            self.note.get_or_insert("Capture truncated at size limit");
            return None;
        }
        let remaining = MAX_CAPTURE_BYTES - self.written;
        if bytes.len() > remaining {
            self.stopped = true;
            self.truncated = true;
            self.note.get_or_insert("Capture truncated at size limit");
            Some(&bytes[..remaining])
        } else {
            Some(bytes)
        }
    }

    fn try_stage(&mut self, bytes: &[u8]) -> bool {
        if self.small.is_none() {
            self.small = MEMORY.try_acquire().ok().map(|permit| Small {
                bytes: Cursor::default(),
                _permit: permit,
            });
        }
        if let Some(small) = &mut self.small
            && small.bytes.get_ref().len().saturating_add(bytes.len()) <= BLOCK
        {
            small.bytes.get_mut().extend_from_slice(bytes);
            self.written = self.written.saturating_add(bytes.len());
            return true;
        }
        false
    }

    fn spool_file(&mut self) -> Arc<Mutex<FileState>> {
        self.file
            .get_or_insert_with(|| Arc::new(Mutex::new(FileState::New(self.directory.clone()))))
            .clone()
    }

    fn flush_staged(&mut self, slot: mpsc::Permit<'static, Job>) {
        let file = self.spool_file();
        if let Some(small) = &mut self.small {
            let drained = std::mem::take(small.bytes.get_mut());
            small.bytes.set_position(0);
            if !drained.is_empty() {
                slot.send(Box::new(move || {
                    file.lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .append(&drained)
                }));
            }
        }
    }

    fn queue_chunk(&mut self, slot: mpsc::Permit<'static, Job>, chunk: &[u8]) {
        let file = self.spool_file();
        let owned = chunk.to_vec();
        self.written = self.written.saturating_add(chunk.len());
        slot.send(Box::new(move || {
            file.lock()
                .unwrap_or_else(|p| p.into_inner())
                .append(&owned)
        }));
    }

    async fn acquire_slot(bounded: bool) -> Result<mpsc::Permit<'static, Job>, TrySlotError> {
        if !bounded {
            return queue::slot().await.map_err(|_| TrySlotError::Unavailable);
        }
        match queue::try_slot() {
            Ok(slot) => Ok(slot),
            Err(TrySlotError::Unavailable) => Err(TrySlotError::Unavailable),
            Err(TrySlotError::Full) => {
                match tokio::time::timeout(STREAM_SPOOL_TIMEOUT, queue::slot()).await {
                    Ok(Ok(slot)) => Ok(slot),
                    Ok(Err(_)) => Err(TrySlotError::Unavailable),
                    Err(_) => Err(TrySlotError::Full),
                }
            }
        }
    }

    async fn write_bytes(&mut self, bytes: &[u8], bounded: bool) {
        let Some(slice) = self.cap_slice(bytes) else {
            return;
        };
        if self.try_stage(slice) {
            return;
        }
        self.appending = true;
        // Keep staged bytes intact until a spool slot is acquired so cancellation preserves them.
        if self
            .small
            .as_ref()
            .is_some_and(|s| !s.bytes.get_ref().is_empty())
        {
            match Self::acquire_slot(bounded).await {
                Ok(slot) => self.flush_staged(slot),
                Err(TrySlotError::Full) => {
                    self.appending = false;
                    self.stopped = true;
                    self.truncated = true;
                    self.note
                        .get_or_insert("Capture truncated under spool backpressure");
                    return;
                }
                Err(TrySlotError::Unavailable) => {
                    self.omit("Temporary capture writer unavailable");
                    return;
                }
            }
        }
        for chunk in slice.chunks(BLOCK) {
            if chunk.len() < BLOCK && self.try_stage(chunk) {
                continue;
            }
            match Self::acquire_slot(bounded).await {
                Ok(slot) => self.queue_chunk(slot, chunk),
                Err(TrySlotError::Full) => {
                    self.appending = false;
                    self.stopped = true;
                    self.truncated = true;
                    self.note
                        .get_or_insert("Capture truncated under spool backpressure");
                    return;
                }
                Err(TrySlotError::Unavailable) => {
                    self.omit("Temporary capture writer unavailable");
                    return;
                }
            }
        }
        self.appending = false;
    }

    pub async fn append(&mut self, bytes: &[u8]) {
        self.write_bytes(bytes, false).await;
    }

    /// Bounded-wait append for live streaming so sustained disk backpressure never stalls delivery.
    pub async fn append_streaming(&mut self, bytes: &[u8]) {
        self.write_bytes(bytes, true).await;
    }

    pub async fn append_frame(&mut self, json: &[u8]) {
        self.append(json).await;
        self.append(b"\n").await;
    }

    pub fn prepend(&mut self, prefix: Buffer) {
        self.note = self.note.or(prefix.note);
        self.truncated |= prefix.truncated;
        self.written = self.written.saturating_add(prefix.written);
        self.prefix = Some(Box::new(prefix));
    }

    pub fn omit(&mut self, reason: &'static str) {
        self.small = None;
        self.file = None;
        self.prefix = None;
        self.omitted = true;
        self.stopped = true;
        self.truncated = true;
        self.note = Some(reason);
    }

    async fn body(&mut self) -> io::Result<Stream> {
        let Some(file) = self.file.take() else {
            return Ok(self
                .small
                .take()
                .map(|b| Box::new(b) as Stream)
                .unwrap_or_else(|| Box::new(io::empty())));
        };
        let tail = self
            .small
            .take()
            .map(|s| s.bytes.into_inner())
            .unwrap_or_default();
        let (send, recv) = oneshot::channel();
        // FIFO completion places the reader after every queued write, including a cancelled relay's last chunk.
        queue::slot().await?.send(Box::new(move || {
            let mut state = std::mem::replace(
                &mut *file.lock().unwrap_or_else(|p| p.into_inner()),
                FileState::Failed,
            );
            if !tail.is_empty() {
                state.append(&tail);
            }
            let reader = match state {
                FileState::Open(spool) => spool.reader().map(|r| Box::new(r) as Stream),
                FileState::New(_) => Ok(Box::new(io::empty()) as Stream),
                FileState::Failed => Err(io::Error::other("temporary capture storage unavailable")),
            };
            let _ = send.send(reader);
        }));
        recv.await
            .map_err(|_| io::Error::other("capture writer unavailable"))?
    }

    pub(super) async fn reader(&mut self) -> io::Result<Stream> {
        if self.appending {
            self.truncated = true;
            self.note
                .get_or_insert("Capture interrupted during a write");
        }
        let body = self.body().await?;
        if let Some(mut before) = self.prefix.take() {
            Ok(Box::new(before.body().await?.chain(body)))
        } else {
            Ok(body)
        }
    }
}
