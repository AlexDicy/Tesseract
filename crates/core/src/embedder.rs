use async_trait::async_trait;

use crate::{Embedding, Result};

/// Turns text into vectors of length 1 that are close together for similar meanings.
#[async_trait]
pub trait Embedder: Send + Sync {
    /// Identifies the model and its version. Vectors of different models cannot be compared.
    fn model(&self) -> &str;

    async fn embed_record(&self, text: &str) -> Result<Vec<f32>>;

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>>;

    /// Records with a lower score than this are probably not what a question asks for.
    fn min_score(&self) -> f32;

    /// Notes with a lower score are clearly about something else.
    fn min_note_score(&self) -> f32;
}

impl dyn Embedder + '_ {
    pub(crate) fn embedding<'a>(&'a self, vector: &'a [f32]) -> Embedding<'a> {
        Embedding { model: self.model(), vector }
    }
}
