use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::code::code_parts;
use crate::ranking::rank;
use crate::service::{ids, valid_text};
use crate::words::{key_words, words};
use crate::{
    Embedder, Record, RecordId, Result, SearchHit, SearchIndex, Tesseract, WordMatch,
    WorkspaceAccess, WorkspaceId,
};

/// How far behind the best hit another one may be. In the search quality test, together with the
/// minimum of the model, this keeps 94 of 100 right records and leaves 3 to 4 hits instead of 10.
const MAX_GAP: f32 = 0.15;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Note,
    Item,
}

/// What a text will be found by.
pub(crate) struct FoundBy {
    words: Vec<String>,
    /// Kept until the vector is stored, see [`SearchModels::current`].
    ///
    /// [`SearchModels::current`]: crate::search_models::SearchModels::current
    model: Arc<dyn Embedder>,
    vector: Vec<f32>,
}

impl FoundBy {
    pub fn index(&self) -> SearchIndex<'_> {
        SearchIndex { words: &self.words, embedding: self.model.embedding(&self.vector) }
    }
}

impl Tesseract {
    pub(crate) async fn found_by(&self, text: &str, context: Option<&str>) -> Result<FoundBy> {
        let text = searchable_text(text, context);
        let model = self.models.current();
        let vector = model.embed_record(&text).await?;
        Ok(FoundBy { words: Vec::from_iter(words(&text)), model, vector })
    }

    /// Best first, from all of the workspaces together. There is always a best one, even if
    /// nothing answers the question.
    pub async fn search(
        &self,
        accesses: &[WorkspaceAccess],
        question: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let question = valid_text(question, "the question is empty")?;
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        let model = self.models.current();
        let workspaces = ids(accesses);
        let (similarities, photo_bonuses) = tokio::try_join!(
            async {
                let vector = model.embed_question(question).await?;
                self.storage.similarities(&workspaces, model.embedding(&vector)).await
            },
            self.photo_bonuses(&workspaces, question),
        )?;
        let words = key_words(question);
        let mut matches = self.storage.word_matches(&workspaces, &words).await?;
        let mut place_matches = Vec::new();
        for access in accesses {
            place_matches.extend(self.place_matches(access, &words).await?);
        }
        let parts = code_parts(question);
        let folded = Vec::from_iter(parts.iter().map(|part| part.folded.clone()));
        let mut code_matches = HashSet::new();
        for WordMatch { word, record } in self.storage.code_matches(&workspaces, &folded).await? {
            match parts.iter().find(|part| part.folded == word) {
                Some(part) if part.is_clear => _ = code_matches.insert(record),
                Some(part) => matches.push(WordMatch { word: part.word.clone(), record }),
                None => {}
            }
        }
        let record_count = self.storage.count_records(&workspaces).await?;

        let mut best = rank(
            &similarities,
            &photo_bonuses,
            &words,
            &matches,
            &place_matches,
            &code_matches,
            record_count,
        );
        best.truncate(limit);
        self.hits(&workspaces, best).await
    }

    /// How many of the first hits of a [`search`](Self::search) are close to the question. The
    /// others are probably about something else, but a few right ones are among them too, so
    /// nobody should be told that they don't exist.
    pub fn count_close(&self, hits: &[SearchHit]) -> usize {
        let Some(best) = hits.first() else { return 0 };
        let minimum = self.models.current().min_score().max(best.score - MAX_GAP);
        hits.iter().take_while(|hit| hit.score >= minimum).count()
    }

    /// The items that are most like a new one with this name, from all of the workspaces together.
    /// As with [`search`](Self::search), the best one may still be something else.
    ///
    /// Places are left out, because the same thing may be anywhere.
    pub async fn similar_items(
        &self,
        accesses: &[WorkspaceAccess],
        name: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let name = valid_text(name, "the name is empty")?;
        self.similar(&*self.models.current(), accesses, name, Kind::Item, limit).await
    }

    /// The notes that may be about the same thing as a new one, from all of the workspaces
    /// together. Leaves out those that are clearly about something else.
    pub async fn similar_notes(
        &self,
        accesses: &[WorkspaceAccess],
        text: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let text = valid_text(text, "the text is empty")?;
        let model = self.models.current();
        let mut hits = self.similar(&*model, accesses, text, Kind::Note, limit).await?;
        hits.retain(|hit| hit.score >= model.min_note_score());
        Ok(hits)
    }

    async fn similar(
        &self,
        model: &dyn Embedder,
        accesses: &[WorkspaceAccess],
        text: &str,
        kind: Kind,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        let workspaces = ids(accesses);
        let items = self.storage.items(&workspaces).await?;
        let is_kind = |record: &RecordId| items.contains(record) == (kind == Kind::Item);
        // As a question, because comparing two records found fewer of the right ones.
        let vector = model.embed_question(text).await?;
        let mut similarities =
            self.storage.similarities(&workspaces, model.embedding(&vector)).await?;
        similarities.retain(|similarity| is_kind(&similarity.record));
        let words = key_words(text);
        let mut matches = self.storage.word_matches(&workspaces, &words).await?;
        matches.retain(|word| is_kind(&word.record));

        let no_codes = HashSet::new();
        let count = similarities.len() as u64;
        let mut best = rank(&similarities, &[], &words, &matches, &[], &no_codes, count);
        best.truncate(limit);
        self.hits(&workspaces, best).await
    }

    async fn hits(
        &self,
        workspaces: &[WorkspaceId],
        best: Vec<(RecordId, f32)>,
    ) -> Result<Vec<SearchHit>> {
        let ids: Vec<RecordId> = best.iter().map(|(id, _)| *id).collect();
        let records = self.storage.records(workspaces, &ids).await?;
        let mut records: HashMap<RecordId, Record> =
            records.into_iter().map(|record| (record.id, record)).collect();
        Ok(best
            .into_iter()
            .filter_map(|(id, score)| {
                let record = records.remove(&id)?;
                Some(SearchHit { record, score })
            })
            .collect())
    }

    /// The items in places whose names, or those of the places around them, contain the words.
    ///
    /// Looked up while searching, so that renaming or moving a place changes no records.
    async fn place_matches(
        &self,
        access: &WorkspaceAccess,
        key_words: &[String],
    ) -> Result<Vec<WordMatch>> {
        let places = self.places(access).await?;
        let mut words_by_place = HashMap::new();
        for place in places.iter() {
            let mut found = words(&places.path(place.id).join(" "));
            found.retain(|word| key_words.contains(word));
            if !found.is_empty() {
                words_by_place.insert(place.id, found);
            }
        }
        let ids = Vec::from_iter(words_by_place.keys().copied());
        let items = self.storage.records_in_places(access.id(), &ids).await?;
        Ok(items
            .into_iter()
            .flat_map(|(place, record)| {
                words_by_place[&place]
                    .iter()
                    .map(move |word| WordMatch { word: word.clone(), record })
            })
            .collect())
    }
}

/// One vector for text and context together finds more than one for each.
pub(crate) fn searchable_text(text: &str, context: Option<&str>) -> String {
    match context {
        Some(context) => format!("{}. {context}", text.trim_end_matches('.')),
        None => text.to_owned(),
    }
}
