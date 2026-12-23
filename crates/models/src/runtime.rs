use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::SessionBuilder;
use tesseract_core::Error;

use crate::files::DownloadError;

pub type AnyError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Debug)]
pub struct Settings {
    /// For the files of the models, about 240 MB.
    pub directory: PathBuf,
    /// The ONNX Runtime library.
    pub onnx_runtime: PathBuf,
    pub threads: usize,
}

impl Settings {
    pub fn session(&self) -> Result<SessionBuilder, AnyError> {
        let session = Session::builder(&self.environment()?)?.with_intra_threads(self.threads);
        // The original error cannot be sent between threads.
        Ok(session.map_err(|error| error.to_string())?)
    }

    /// The library allows a single one for the whole life of the program.
    fn environment(&self) -> Result<Environment, AnyError> {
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
