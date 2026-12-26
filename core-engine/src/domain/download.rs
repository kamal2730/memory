use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::domain::model::{DownloadProgress, DownloadStatus};

pub struct DownloadTask {
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<DownloadProgress>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl DownloadTask {
    pub fn new(
        cancel: Arc<AtomicBool>,
        progress: Arc<Mutex<DownloadProgress>>,
        thread: JoinHandle<()>,
    ) -> Self {
        Self {
            cancel,
            progress,
            thread: Mutex::new(Some(thread)),
        }
    }

    pub fn completed(progress: DownloadProgress) -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(true)),
            progress: Arc::new(Mutex::new(progress)),
            thread: Mutex::new(None),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    pub fn progress(&self) -> DownloadProgress {
        self.progress
            .lock()
            .map(|p| p.clone())
            .unwrap_or(DownloadProgress {
                status: DownloadStatus::Failed,
                downloaded_bytes: 0,
                total_bytes: None,
                message: Some("Progress lock poisoned".to_string()),
            })
    }

    pub fn is_finished(&self) -> bool {
        self.thread
            .lock()
            .map(|t| t.as_ref().is_none_or(|h| h.is_finished()))
            .unwrap_or(true)
    }
}
