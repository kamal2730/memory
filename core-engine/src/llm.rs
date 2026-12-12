use crate::memory::{CoreEngine, EngineError};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use std::sync::OnceLock;

static LLAMA_BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();

fn get_backend() -> Result<&'static LlamaBackend, EngineError> {
    let res = LLAMA_BACKEND.get_or_init(|| {
        LlamaBackend::init().map_err(|e| format!("LlamaBackend init failed: {e}"))
    });
    res.as_ref()
        .map_err(|reason| EngineError::DatabaseError { reason: reason.clone() })
}

#[derive(Default)]
pub struct LlmState {
    pub model: Option<LlamaModel>,
    pub loaded_path: Option<String>,
}

#[uniffi::export]
impl CoreEngine {
    pub fn load_model(&self, model_path: String) -> Result<String, EngineError> {
        let backend = get_backend()?;
        let mut llm = self.llm.lock().map_err(|_| EngineError::LockPoisoned)?;

        if llm.loaded_path.as_deref() == Some(model_path.as_str()) {
            if let Some(model) = llm.model.as_ref() {
                return Ok(format!(
                    "Already loaded (vocab: {}, params: {})",
                    model.n_vocab(),
                    model.n_params()
                ));
            }
        }

        llm.model = None;
        llm.loaded_path = None;

        let params = LlamaModelParams::default();
        let model = LlamaModel::load_from_file(backend, &model_path, &params).map_err(|e| {
            EngineError::DatabaseError {
                reason: format!("Failed to load GGUF: {e}"),
            }
        })?;

        let summary = format!(
            "Loaded GGUF (vocab: {}, params: {})",
            model.n_vocab(),
            model.n_params()
        );

        llm.model = Some(model);
        llm.loaded_path = Some(model_path);

        Ok(summary)
    }
}