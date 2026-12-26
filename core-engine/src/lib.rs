pub mod domain;
pub mod ffi;
pub mod infra;

pub use domain::error::EngineError;
pub use domain::model::{ExcuseEntry, TaskItem};
pub use ffi::{CoreEngine, DownloadHandle, DownloadProgressCallback, get_engine_status};

uniffi::setup_scaffolding!();
