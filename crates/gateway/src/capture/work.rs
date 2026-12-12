use bochi_ai_trace_context::in_current_context;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, OnceLock},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::{
    sync::CancellationToken,
    task::{TaskTracker, task_tracker::TaskTrackerToken},
};

type Job = Pin<Box<dyn Future<Output = ()> + Send>>;

const CAPTURE_SLOTS: usize = 64;

pub(crate) struct Work {
    tasks: TaskTracker,
    slots: Arc<Semaphore>,
    pub stop: CancellationToken,
    sender: OnceLock<mpsc::Sender<Job>>,
}
impl Default for Work {
    fn default() -> Self {
        Self {
            tasks: TaskTracker::new(),
            stop: CancellationToken::new(),
            sender: OnceLock::new(),
            slots: Arc::new(Semaphore::new(CAPTURE_SLOTS)),
        }
    }
}
impl Work {
    /// Non-blocking capture slot acquisition so saturated captures never stall live inference.
    pub fn try_slot(&self) -> Option<OwnedSemaphorePermit> {
        self.slots.clone().try_acquire_owned().ok()
    }
    pub fn ticket(&self) -> TaskTrackerToken {
        self.tasks.token()
    }
    pub fn submit(&self, future: impl Future<Output = ()> + Send + 'static) {
        let sender = self.sender.get_or_init(|| {
            let (sender, mut jobs) = mpsc::channel::<Job>(CAPTURE_SLOTS);
            tokio::spawn(async move {
                while let Some(job) = jobs.recv().await {
                    job.await;
                }
            });
            sender
        });
        // The job runs on the queue's task, still part of the request that submitted it.
        let job = Box::pin(self.tasks.track_future(in_current_context(future)));
        if sender.try_send(job).is_err() {
            tracing::warn!("capture persistence queue saturated; dropping capture");
        }
    }
    pub async fn drain(&self) {
        self.stop.cancel();
        self.tasks.close();
        self.tasks.wait().await;
    }
}
