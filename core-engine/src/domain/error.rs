#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum EngineError {
    #[error("Database error: {reason}")]
    Database { reason: String },
    #[error("Model error: {reason}")]
    Model { reason: String },
    #[error("Download error: {reason}")]
    Download { reason: String },
    #[error("Engine lock poisoned")]
    LockPoisoned,
}

impl From<rusqlite::Error> for EngineError {
    fn from(err: rusqlite::Error) -> Self {
        EngineError::Database {
            reason: err.to_string(),
        }
    }
}

impl From<std::io::Error> for EngineError {
    fn from(err: std::io::Error) -> Self {
        EngineError::Download {
            reason: err.to_string(),
        }
    }
}

impl From<ureq::Error> for EngineError {
    fn from(err: ureq::Error) -> Self {
        EngineError::Download {
            reason: err.to_string(),
        }
    }
}
