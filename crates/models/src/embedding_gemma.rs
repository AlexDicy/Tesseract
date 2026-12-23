use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use ort::session::Session;
use ort::value::TensorRef;
use tesseract_core::{Embedder, Error, Result};
use tokenizers::{EncodeOptions, Tokenizer};
use tokio::sync::OnceCell;
use tokio::task::spawn_blocking;

use crate::files::ModelFile;
use crate::languages::LanguageCorrection;
use crate::runtime::{AnyError, Settings, failure};

const MAX_TOKENS: usize = 2048;
const DIMENSIONS: usize = 768;

// The model was trained with these prefixes.
const RECORD_PREFIX: &str = "title: none | text: ";
const QUESTION_PREFIX: &str = "task: search result | query: ";

/// What differs between the versions of the model.
pub struct Definition {
    /// Must change together with the files, because vectors of different models do not mix.
    pub id: &'static str,
    pub tokenizer: ModelFile,
    pub network: ModelFile,
    /// Next to the network, which looks for this name.
    pub weights: ModelFile,
    /// Made by the test `languages`.
    pub languages: &'static [u8],
    /// See [`Embedder::min_note_score`].
    pub min_note_score: f32,
}

/// [EmbeddingGemma](https://ai.google.dev/gemma/docs/embeddinggemma), loaded when first needed.
pub struct EmbeddingGemma {
    definition: &'static Definition,
    settings: Settings,
    languages: LanguageCorrection,
    loaded: OnceCell<Arc<Mutex<Loaded>>>,
}

struct Loaded {
    tokenizer: Tokenizer,
    session: Session,
}

impl EmbeddingGemma {
    pub fn new(definition: &'static Definition, settings: Settings) -> Self {
        let languages = LanguageCorrection::from_bytes(definition.languages, DIMENSIONS);
        Self { definition, settings, languages, loaded: OnceCell::new() }
    }

    async fn embed(&self, text: String) -> Result<Vec<f32>> {
        let loaded = self
            .loaded
            .get_or_try_init(|| async {
                let (definition, settings) = (self.definition, self.settings.clone());
                let loaded = run_blocking(move || Loaded::load(definition, &settings)).await?;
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
        self.definition.id
    }

    async fn embed_record(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(format!("{RECORD_PREFIX}{text}")).await
    }

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>> {
        let mut vector = self.embed(format!("{QUESTION_PREFIX}{question}")).await?;
        self.languages.apply(&mut vector);
        Ok(with_length_1(&vector))
    }

    fn min_note_score(&self) -> f32 {
        self.definition.min_note_score
    }
}

impl Loaded {
    fn load(definition: &Definition, settings: &Settings) -> std::result::Result<Self, AnyError> {
        let tokenizer = definition.tokenizer.ensure(&settings.directory)?;
        definition.weights.ensure(&settings.directory)?;
        let network = definition.network.ensure(&settings.directory)?;
        Ok(Self {
            tokenizer: tokenizers::from_file(tokenizer)?,
            session: settings.session()?.commit_from_file(network)?,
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

fn with_length_1(vector: &[f32]) -> Vec<f32> {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    vector.iter().map(|value| value / length).collect()
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, AnyError> + Send + 'static,
) -> Result<T> {
    spawn_blocking(work).await.map_err(Error::model)?.map_err(failure)
}
