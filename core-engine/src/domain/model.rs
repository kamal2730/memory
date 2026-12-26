#[derive(Debug, Clone, uniffi::Record)]
pub struct TaskItem {
    pub id: i64,
    pub title: String,
    pub status: String,
    pub postpone_count: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ExcuseEntry {
    pub id: i64,
    pub task_id: Option<i64>,
    pub excuse_text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ModelDescriptor {
    pub name: String,
    pub filename: String,
    pub url: String,
    pub expected_bytes: Option<u64>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ModelInfo {
    pub path: String,
    pub vocab: i32,
    pub params: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadStatus {
    Idle,
    Downloading,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DownloadProgress {
    pub status: DownloadStatus,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub message: Option<String>,
}

impl DownloadProgress {
    pub fn terminal(&self) -> bool {
        matches!(
            self.status,
            DownloadStatus::Completed | DownloadStatus::Cancelled | DownloadStatus::Failed
        )
    }
}

pub fn default_model() -> ModelDescriptor {
    ModelDescriptor {
        name: "Qwen2.5-1.5B-Instruct (Q4_K_M)".to_string(),
        filename: "qwen2.5-1.5b-instruct-q4_k_m.gguf".to_string(),
        url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf?download=true".to_string(),
        expected_bytes: None,
        sha256: None,
    }
}
