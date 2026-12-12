mod memory;
mod llm;

pub use memory::{CoreEngine, EngineError, ExcuseEntry, TaskItem};

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn get_engine_status() -> String {
    "Rust Core Engine connected via UniFFI!".to_string()
}