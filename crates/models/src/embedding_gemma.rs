use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;
use tesseract_core::{Embedder, Error, Result};
use tokenizers::{EncodeOptions, Tokenizer};
use tokio::sync::OnceCell;
use tokio::task::spawn_blocking;

use crate::files::{DownloadError, ModelFile};

type AnyError = Box<dyn std::error::Error + Send + Sync>;

/// Must change together with the files below, because vectors of different models do not mix.
const MODEL: &str = "embeddinggemma-300m-q4@5090578d";

const TOKENIZER: ModelFile = ModelFile {
    name: "tokenizer.json",
    url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/tokenizer.json",
    sha256: "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47",
};
const NETWORK: ModelFile = ModelFile {
    name: "model_q4.onnx",
    url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_q4.onnx",
    sha256: "ad1dfee81a70f7944b9b9d1cc6e48075b832881cf33fab2f2b248be78f3f0043",
};
/// The network looks for this name.
const WEIGHTS: ModelFile = ModelFile {
    name: "model_q4.onnx_data",
    url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_q4.onnx_data",
    sha256: "599962c3143b040de2dd05e5975be3e9091dd067cacc6a8f7186e3203bab9e02",
};

const MAX_TOKENS: usize = 2048;

// The model was trained with these prefixes.
const RECORD_PREFIX: &str = "title: none | text: ";
const QUESTION_PREFIX: &str = "task: search result | query: ";

#[derive(Clone, Debug)]
pub struct Settings {
    /// For the model's files, about 220 MB.
    pub directory: PathBuf,
    /// The ONNX Runtime library.
    pub onnx_runtime: PathBuf,
    pub threads: usize,
}

/// [EmbeddingGemma](https://ai.google.dev/gemma/docs/embeddinggemma) in its 4-bit version.
///
/// Downloaded and loaded when first needed.
pub struct EmbeddingGemma {
    settings: Settings,
    loaded: OnceCell<Arc<Mutex<Loaded>>>,
}

struct Loaded {
    tokenizer: Tokenizer,
    session: Session,
}

impl EmbeddingGemma {
    pub fn new(settings: Settings) -> Self {
        Self { settings, loaded: OnceCell::new() }
    }

    async fn embed(&self, text: String) -> Result<Vec<f32>> {
        let loaded = self
            .loaded
            .get_or_try_init(|| async {
                let settings = self.settings.clone();
                let loaded = run_blocking(move || Loaded::load(&settings)).await?;
                Ok::<_, Error>(Arc::new(Mutex::new(loaded)))
            })
            .await?;
        let loaded = Arc::clone(loaded);
        run_blocking(move || {
            let mut loaded = loaded.lock().unwrap_or_else(PoisonError::into_inner);
            loaded.embed(&text)
        })
        .await
    }
}

#[async_trait]
impl Embedder for EmbeddingGemma {
    fn model(&self) -> &str {
        MODEL
    }

    async fn embed_record(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(format!("{RECORD_PREFIX}{text}")).await
    }

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>> {
        self.embed(format!("{QUESTION_PREFIX}{question}")).await
    }
}

impl Loaded {
    fn load(settings: &Settings) -> std::result::Result<Self, AnyError> {
        let tokenizer = TOKENIZER.ensure(&settings.directory)?;
        WEIGHTS.ensure(&settings.directory)?;
        let network = NETWORK.ensure(&settings.directory)?;
        Ok(Self {
            tokenizer: tokenizers::from_file(tokenizer)?,
            session: Session::builder(&environment(&settings.onnx_runtime)?)?
                .with_intra_threads(settings.threads)
                // The original error cannot be sent between threads.
                .map_err(|error| error.to_string())?
                .commit_from_file(network)?,
        })
    }

    fn embed(&mut self, text: &str) -> std::result::Result<Vec<f32>, AnyError> {
        let encodings = self.tokenizer.encode(text, &EncodeOptions::default()).wait()?;
        let encoding = encodings.first().ok_or("the tokenizer returned nothing")?;
        let mut tokens: Vec<i64> = encoding.ids().iter().map(|&id| i64::from(id)).collect();
        if tokens.len() > MAX_TOKENS {
            // Keep the last token, which marks the end of the text.
            tokens.drain(MAX_TOKENS - 1..tokens.len() - 1);
        }

        let mask = vec![1_i64; tokens.len()];
        let shape = [1, tokens.len()];
        let outputs = self.session.run(ort::inputs![
            "input_ids" => TensorRef::from_array_view((shape, tokens.as_slice()))?,
            "attention_mask" => TensorRef::from_array_view((shape, mask.as_slice()))?,
        ])?;
        let (_, vector) = outputs["sentence_embedding"].try_extract_tensor::<f32>()?;
        Ok(with_length_1(vector))
    }
}

fn environment(onnx_runtime: &Path) -> std::result::Result<Environment, AnyError> {
    Ok(ort::environment::init_from(onnx_runtime)?.with_telemetry(false).build()?)
}

fn with_length_1(vector: &[f32]) -> Vec<f32> {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    vector.iter().map(|value| value / length).collect()
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, AnyError> + Send + 'static,
) -> Result<T> {
    spawn_blocking(work).await.map_err(Error::model)?.map_err(|error| {
        match error.downcast_ref::<DownloadError>() {
            Some(DownloadError::Request { .. }) => Error::unavailable(error),
            _ => Error::model(error),
        }
    })
}
