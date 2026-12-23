use std::collections::HashMap;
use std::mem;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use tokio::time::{Instant, sleep};

use crate::retry::retry;
use crate::service::searchable_text;
use crate::{Embedder, Result, Tesseract};

const REFRESH_BATCH: u32 = 64;
const REPORT_INTERVAL: Duration = Duration::from_secs(60);
const UNUSED_CHECK_INTERVAL: Duration = Duration::from_millis(100);

/// The model that search uses, and the one that it should use.
pub(crate) struct SearchModels {
    chosen: Arc<dyn Embedder>,
    current: RwLock<Arc<dyn Embedder>>,
}

impl SearchModels {
    pub fn new(
        chosen: Box<dyn Embedder>,
        others: Vec<Box<dyn Embedder>>,
        vectors: &HashMap<String, u64>,
    ) -> Self {
        let count = |embedder: &dyn Embedder| vectors.get(embedder.model()).copied().unwrap_or(0);
        let chosen: Arc<dyn Embedder> = chosen.into();
        let best_other = others.into_iter().max_by_key(|other| count(&**other));
        let current = match best_other {
            Some(other) if count(&*other) > count(&*chosen) => other.into(),
            _ => Arc::clone(&chosen),
        };
        Self { chosen, current: RwLock::new(current) }
    }

    /// Keep it until the vector is stored or compared, because the vectors of a replaced model are
    /// deleted once nothing uses it any more.
    pub fn current(&self) -> Arc<dyn Embedder> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Returns the replaced model, if it was another one.
    fn change(&self) -> Option<Arc<dyn Embedder>> {
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        let replaced = mem::replace(&mut *current, Arc::clone(&self.chosen));
        (replaced.model() != self.chosen.model()).then_some(replaced)
    }
}

impl Tesseract {
    /// Loads the models, so that the first person does not have to wait for them.
    pub async fn warm_up(&self) -> Result<()> {
        let model = self.models.current();
        retry(|| model.embed_question("ready?")).await?;
        self.warm_up_photo_model().await
    }

    /// Gives every record a vector of the chosen model, and returns how many needed one. If search
    /// still uses another model, it does so until all vectors are there.
    ///
    /// Can be interrupted and started again.
    pub async fn refresh_embeddings(&self) -> Result<usize> {
        let (used, chosen) = (self.models.current().model().to_owned(), self.models.chosen.model());
        if used != chosen {
            tracing::info!("calculating the vectors of {chosen}; until then, search uses {used}");
        }
        let mut refreshed = self.add_missing_embeddings().await?;
        if let Some(replaced) = self.models.change() {
            while Arc::strong_count(&replaced) > 1 {
                sleep(UNUSED_CHECK_INTERVAL).await;
            }
            // Frees its memory.
            drop(replaced);
            // For records that were saved in the last moment.
            refreshed += self.add_missing_embeddings().await?;
            tracing::info!("search now uses {chosen}");
        }
        retry(|| self.storage.delete_other_embeddings(chosen)).await?;
        Ok(refreshed)
    }

    async fn add_missing_embeddings(&self) -> Result<usize> {
        let chosen = &*self.models.chosen;
        let mut added = 0;
        let mut last_report = Instant::now();
        loop {
            let records =
                retry(|| self.storage.records_without_embedding(chosen.model(), REFRESH_BATCH))
                    .await?;
            if records.is_empty() {
                return Ok(added);
            }
            for record in &records {
                let text = searchable_text(&record.text, record.context.as_deref());
                let vector = chosen.embed_record(&text).await?;
                retry(|| self.storage.set_embedding(record, chosen.embedding(&vector))).await?;
            }
            added += records.len();
            if last_report.elapsed() >= REPORT_INTERVAL {
                last_report = Instant::now();
                self.report_progress().await?;
            }
        }
    }

    async fn report_progress(&self) -> Result<()> {
        let counts = retry(|| self.storage.embedding_counts()).await?;
        let model = self.models.chosen.model();
        let done = counts.get(model).copied().unwrap_or(0);
        let all = counts.values().max().copied().unwrap_or(0);
        tracing::info!("calculated {done} of about {all} vectors for {model}");
        Ok(())
    }
}
