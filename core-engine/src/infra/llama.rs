use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use std::sync::{Mutex, OnceLock};

use crate::domain::error::EngineError;
use crate::domain::model::ModelInfo;
use crate::domain::ports::InferenceProvider;

static LLAMA_BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();

fn backend() -> Result<&'static LlamaBackend, EngineError> {
    let res = LLAMA_BACKEND
        .get_or_init(|| LlamaBackend::init().map_err(|e| format!("LlamaBackend init failed: {e}")));
    res.as_ref().map_err(|reason| EngineError::Model {
        reason: reason.clone(),
    })
}

struct LoadedModel {
    _model: LlamaModel,
    info: ModelInfo,
}

#[derive(Default)]
pub struct LlamaInferenceProvider {
    state: Mutex<Option<LoadedModel>>,
}

impl InferenceProvider for LlamaInferenceProvider {
    fn load_model(&self, path: &str) -> Result<ModelInfo, EngineError> {
        let backend = backend()?;
        let mut state = self.state.lock().map_err(|_| EngineError::LockPoisoned)?;

        if let Some(loaded) = state.as_ref()
            && loaded.info.path == path
        {
            return Ok(loaded.info.clone());
        }

        *state = None;

        let params = LlamaModelParams::default();
        let model =
            LlamaModel::load_from_file(backend, path, &params).map_err(|e| EngineError::Model {
                reason: format!("Failed to load GGUF: {e}"),
            })?;

        let info = ModelInfo {
            path: path.to_string(),
            vocab: model.n_vocab(),
            params: model.n_params(),
        };
        *state = Some(LoadedModel {
            _model: model,
            info: info.clone(),
        });
        Ok(info)
    }

    fn unload_model(&self) -> Result<(), EngineError> {
        let mut state = self.state.lock().map_err(|_| EngineError::LockPoisoned)?;
        *state = None;
        Ok(())
    }

    fn loaded_info(&self) -> Option<ModelInfo> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.as_ref().map(|loaded| loaded.info.clone()))
    }
}
