use std::{io, sync::OnceLock};
use tokio::sync::mpsc::{self, error::TrySendError};

pub(super) type Job = Box<dyn FnOnce() + Send>;
static WRITER: OnceLock<Option<mpsc::Sender<Job>>> = OnceLock::new();

pub(super) enum TrySlotError {
    Full,
    Unavailable,
}

fn sender() -> Option<&'static mpsc::Sender<Job>> {
    WRITER
        .get_or_init(|| {
            let (sender, mut work) = mpsc::channel::<Job>(128);
            std::thread::Builder::new()
                .name("capture-spool".into())
                .spawn(move || {
                    while let Some(job) = work.blocking_recv() {
                        job();
                    }
                })
                .ok()
                .map(|_| sender)
        })
        .as_ref()
}

/// Non-blocking slot reservation for the live streaming fast path.
pub(super) fn try_slot() -> Result<mpsc::Permit<'static, Job>, TrySlotError> {
    let tx = sender().ok_or(TrySlotError::Unavailable)?;
    tx.try_reserve().map_err(|err| match err {
        TrySendError::Full(()) => TrySlotError::Full,
        TrySendError::Closed(()) => TrySlotError::Unavailable,
    })
}

// Reserving the channel slot before copying a chunk bounds queued plaintext under contention.
pub(super) async fn slot() -> io::Result<mpsc::Permit<'static, Job>> {
    sender()
        .ok_or_else(|| io::Error::other("cannot start capture writer"))?
        .reserve()
        .await
        .map_err(|_| io::Error::other("capture writer unavailable"))
}
