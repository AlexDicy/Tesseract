use async_trait::async_trait;

use crate::Result;

/// Turns text into vectors of length 1 that are close together for similar meanings.
#[async_trait]
pub trait Embedder: Send + Sync {
    /// Identifies the model and its version. Vectors of different models cannot be compared.
    fn model(&self) -> &str;

    async fn embed_record(&self, text: &str) -> Result<Vec<f32>>;

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>>;
}
