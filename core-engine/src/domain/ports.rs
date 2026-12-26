use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::download::DownloadTask;
use crate::domain::error::EngineError;
use crate::domain::model::{DownloadProgress, ExcuseEntry, ModelDescriptor, ModelInfo, TaskItem};

pub trait MemoryRepository: Send + Sync {
    fn save_task(&self, title: &str) -> Result<i64, EngineError>;
    fn fetch_tasks(&self) -> Result<Vec<TaskItem>, EngineError>;
    fn log_excuse(&self, task_id: Option<i64>, excuse_text: &str) -> Result<i64, EngineError>;
    fn fetch_excuses(&self) -> Result<Vec<ExcuseEntry>, EngineError>;
}

pub trait InferenceProvider: Send + Sync {
    fn load_model(&self, path: &str) -> Result<ModelInfo, EngineError>;
    fn unload_model(&self) -> Result<(), EngineError>;
    fn loaded_info(&self) -> Option<ModelInfo>;
}

pub trait ModelDownloader: Send + Sync {
    fn start(
        &self,
        dir: PathBuf,
        descriptor: ModelDescriptor,
        on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    ) -> Result<Arc<DownloadTask>, EngineError>;
}
