use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::domain::download::DownloadTask;
use crate::domain::error::EngineError;
use crate::domain::model::{
    DownloadProgress, ExcuseEntry, ModelDescriptor, ModelInfo, TaskItem, default_model,
};
use crate::domain::ports::{InferenceProvider, MemoryRepository, ModelDownloader};
use crate::infra::download::UreqModelDownloader;
use crate::infra::llama::LlamaInferenceProvider;
use crate::infra::sqlite::SqliteMemoryRepository;

#[uniffi::export(callback_interface)]
pub trait DownloadProgressCallback: Send + Sync {
    fn on_progress(&self, progress: DownloadProgress);
}

#[derive(uniffi::Object)]
pub struct DownloadHandle {
    task: Arc<DownloadTask>,
}

#[uniffi::export]
impl DownloadHandle {
    pub fn cancel(&self) {
        self.task.cancel();
    }

    pub fn progress(&self) -> DownloadProgress {
        self.task.progress()
    }

    pub fn is_finished(&self) -> bool {
        self.task.is_finished()
    }
}

#[derive(uniffi::Object)]
pub struct CoreEngine {
    repo: Arc<dyn MemoryRepository>,
    inference: Arc<dyn InferenceProvider>,
    downloader: Arc<dyn ModelDownloader>,
    model_dir: PathBuf,
}

impl CoreEngine {
    fn build(db_path: String, model_dir: String) -> Result<Self, EngineError> {
        Ok(Self {
            repo: Arc::new(SqliteMemoryRepository::open(&db_path)?),
            inference: Arc::new(LlamaInferenceProvider::default()),
            downloader: Arc::new(UreqModelDownloader::new()),
            model_dir: PathBuf::from(model_dir),
        })
    }

    fn model_path(&self) -> PathBuf {
        self.model_dir.join(&default_model().filename)
    }
}

#[uniffi::export]
impl CoreEngine {
    #[uniffi::constructor]
    pub fn new(db_path: String) -> Result<Self, EngineError> {
        let model_dir = Path::new(&db_path)
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join("models");
        Self::build(db_path, model_dir.to_string_lossy().into_owned())
    }

    #[uniffi::constructor]
    pub fn new_with_model_dir(db_path: String, model_dir: String) -> Result<Self, EngineError> {
        Self::build(db_path, model_dir)
    }

    pub fn model_descriptor(&self) -> ModelDescriptor {
        default_model()
    }

    pub fn save_task(&self, title: String) -> Result<i64, EngineError> {
        self.repo.save_task(&title)
    }

    pub fn fetch_tasks(&self) -> Result<Vec<TaskItem>, EngineError> {
        self.repo.fetch_tasks()
    }

    pub fn log_excuse(
        &self,
        task_id: Option<i64>,
        excuse_text: String,
    ) -> Result<i64, EngineError> {
        self.repo.log_excuse(task_id, &excuse_text)
    }

    pub fn fetch_excuses(&self) -> Result<Vec<ExcuseEntry>, EngineError> {
        self.repo.fetch_excuses()
    }

    pub fn load_model(&self, model_path: String) -> Result<String, EngineError> {
        let info = self.inference.load_model(&model_path)?;
        Ok(format!(
            "Loaded GGUF (vocab: {}, params: {})",
            info.vocab, info.params
        ))
    }

    pub fn unload_model(&self) -> Result<(), EngineError> {
        self.inference.unload_model()
    }

    pub fn loaded_model_info(&self) -> Option<ModelInfo> {
        self.inference.loaded_info()
    }

    pub fn is_model_ready(&self) -> bool {
        std::fs::metadata(self.model_path())
            .map(|meta| meta.is_file() && meta.len() > 0)
            .unwrap_or(false)
    }

    pub fn model_file_path(&self) -> String {
        self.model_path().to_string_lossy().into_owned()
    }

    pub fn model_file_size(&self) -> u64 {
        std::fs::metadata(self.model_path())
            .map(|meta| meta.len())
            .unwrap_or(0)
    }

    pub fn start_model_download(
        &self,
        callback: Box<dyn DownloadProgressCallback>,
    ) -> Result<Arc<DownloadHandle>, EngineError> {
        let on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync> =
            Arc::new(move |progress| callback.on_progress(progress));
        let task = self
            .downloader
            .start(self.model_dir.clone(), default_model(), on_progress)?;
        Ok(Arc::new(DownloadHandle { task }))
    }

    pub fn delete_model(&self) -> Result<(), EngineError> {
        self.inference.unload_model()?;
        let filename = &default_model().filename;
        let model_file = self.model_dir.join(filename);
        let part_file = self.model_dir.join(format!("{filename}.part"));
        for file in [model_file, part_file] {
            if file.exists() {
                std::fs::remove_file(&file).map_err(|e| EngineError::Download {
                    reason: format!("Failed to delete {}: {e}", file.display()),
                })?;
            }
        }
        Ok(())
    }
}

#[uniffi::export]
pub fn get_engine_status() -> String {
    format!(
        "Rust Core Engine {} connected via UniFFI!",
        env!("CARGO_PKG_VERSION")
    )
}
