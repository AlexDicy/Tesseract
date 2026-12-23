use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ort::environment::Environment;
use ort::ep;
use ort::session::Session;
use ort::session::builder::SessionBuilder;
use tesseract_core::{Error, Result};
use tokenizers::{EncodeOptions, Tokenizer};
use tokio::task::spawn_blocking;

use crate::files::DownloadError;

/// About as much as people write at most. Longer texts would take a lot of memory.
const MAX_TOKENS: usize = 2048;

pub type AnyError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Debug)]
pub struct Settings {
    /// For the files of the models.
    pub directory: PathBuf,
    /// The ONNX Runtime library.
    pub onnx_runtime: PathBuf,
    pub threads: usize,
}

impl Settings {
    pub fn session(&self) -> std::result::Result<SessionBuilder, AnyError> {
        let session = Session::builder(&self.environment()?)?.with_intra_threads(self.threads);
        // The original error cannot be sent between threads.
        Ok(session.map_err(|error| error.to_string())?)
    }

    /// Uses as little memory as possible, for a network that is only needed for one photo.
    pub fn session_for_photo(&self, network: &Path) -> std::result::Result<Session, AnyError> {
        // Photos have different sizes, for which it would keep more and more memory.
        let provider = ep::CPU::default().with_arena_allocator(false).build();
        let session = self.session()?.with_execution_providers([provider]);
        let session = session.map_err(|error| error.to_string())?.with_memory_pattern(false);
        Ok(session.map_err(|error| error.to_string())?.commit_from_file(network)?)
    }

    /// The library allows a single one for the whole life of the program.
    fn environment(&self) -> std::result::Result<Environment, AnyError> {
        static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
        let mut environment = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(environment) = &*environment {
            return Ok(environment.clone());
        }
        let new = ort::environment::init_from(&self.onnx_runtime)?.with_telemetry(false).build()?;
        Ok(environment.insert(new).clone())
    }
}

pub fn failure(error: AnyError) -> Error {
    match error.downcast_ref::<DownloadError>() {
        Some(DownloadError::Request { .. }) => Error::unavailable(error),
        _ => Error::model(error),
    }
}

pub async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, AnyError> + Send + 'static,
) -> Result<T> {
    spawn_blocking(work).await.map_err(Error::model)?.map_err(failure)
}

pub fn tokens(tokenizer: &Tokenizer, text: &str) -> std::result::Result<Vec<i64>, AnyError> {
    let encodings = tokenizer.encode(text, &EncodeOptions::default()).wait()?;
    let encoding = encodings.first().ok_or("the tokenizer returned nothing")?;
    let mut tokens: Vec<i64> = encoding.ids().iter().map(|&id| i64::from(id)).collect();
    if tokens.len() > MAX_TOKENS {
        // Keep the last token, which marks the end of the text.
        tokens.drain(MAX_TOKENS - 1..tokens.len() - 1);
    }
    Ok(tokens)
}

pub fn with_length_1(vector: &[f32]) -> Vec<f32> {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    vector.iter().map(|value| value / length).collect()
}
