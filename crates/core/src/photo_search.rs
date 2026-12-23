//! Finds records by what is visible in their photos, even if their text says little.

use std::sync::Arc;

use async_trait::async_trait;

use crate::retry::retry;
use crate::{Embedding, PhotoId, PhotoSize, RecordId, Result, Tesseract, WorkspaceId};

/// Counted before each attempt, so that a photo on which Tesseract crashes is given up as well.
const MAX_ATTEMPTS: u32 = 3;
/// Each takes seconds, and the codes of a photo that arrives in the meantime have to wait.
const BATCH: u32 = 4;

/// Turns photos and questions into vectors of length 1 that are close together if the photo shows
/// what the question asks for.
#[async_trait]
pub trait PhotoEmbedder: Send + Sync {
    /// Identifies the model and its version. Vectors of different models cannot be compared.
    fn model(&self) -> &str;

    /// Gets what is needed, such as the files of the model.
    async fn prepare(&self) -> Result<()>;

    /// Takes a JPEG. May need seconds.
    async fn embed_photo(&self, photo: Vec<u8>) -> Result<Vec<f32>>;

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>>;

    /// What a photo with this similarity adds to the score of its record.
    fn bonus(&self, similarity: f32) -> f32;
}

impl Tesseract {
    /// Gives some of the photos without a vector one, newest first, and returns how many. Call it
    /// again until there are none left.
    ///
    /// One that fails does not stop the others, and is tried again by a later call.
    pub async fn embed_photos(&self) -> Result<usize> {
        let Some(model) = &self.photo_model else { return Ok(0) };
        let photos =
            retry(|| self.storage.photos_without_embedding(model.model(), MAX_ATTEMPTS, BATCH))
                .await?;
        if photos.is_empty() {
            return Ok(0);
        }
        // Not an attempt, because it says nothing about the photos.
        retry(|| model.prepare()).await?;
        let mut embedded = 0;
        let mut failure = None;
        for photo in photos {
            retry(|| self.storage.count_embedding_attempt(photo)).await?;
            match self.embed_photo(&**model, photo).await {
                Ok(()) => embedded += 1,
                Err(error) => failure = Some(error),
            }
        }
        failure.map_or(Ok(embedded), Err)
    }

    async fn embed_photo(&self, model: &dyn PhotoEmbedder, photo: PhotoId) -> Result<()> {
        let pixels = self.photos.read(photo, PhotoSize::Large).await?;
        let vector = model.embed_photo(pixels).await?;
        let embedding = Embedding { model: model.model(), vector: &vector };
        retry(|| self.storage.set_photo_embedding(photo, embedding)).await
    }

    pub(crate) async fn warm_up_photo_model(&self) -> Result<()> {
        if let Some(model) = retry(|| self.used_photo_model()).await? {
            retry(|| model.embed_question("ready?")).await?;
        }
        Ok(())
    }

    /// What the photos of records add to their scores. If the model fails, the texts still
    /// answer the question.
    pub(crate) async fn photo_bonuses(
        &self,
        workspaces: &[WorkspaceId],
        question: &str,
    ) -> Result<Vec<(RecordId, f32)>> {
        let Some(model) = self.used_photo_model().await? else { return Ok(Vec::new()) };
        let vector = match model.embed_question(question).await {
            Ok(vector) => vector,
            Err(error) => {
                tracing::error!(error = ?error, "searched without the photos");
                return Ok(Vec::new());
            }
        };
        let question = Embedding { model: model.model(), vector: &vector };
        let similarities = self.storage.photo_similarities(workspaces, question).await?;
        Ok(similarities.iter().map(|s| (s.record, model.bonus(s.value))).collect())
    }

    /// Nothing if there are no photos to search, so that the model is not loaded for nothing.
    async fn used_photo_model(&self) -> Result<Option<&Arc<dyn PhotoEmbedder>>> {
        let Some(model) = &self.photo_model else { return Ok(None) };
        let is_used = self.storage.has_photo_embeddings(model.model()).await?;
        Ok(is_used.then_some(model))
    }
}
