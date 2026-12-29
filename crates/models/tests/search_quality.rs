//! Asks the real models the questions in `tests/search_quality`.
//!
//! Needs ONNX Runtime and downloads the models:
//! `ORT_DYLIB_PATH=… cargo test --release --test search_quality -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use tesseract_core::{Draft, RecordId, Result, SearchHit, Stock, Tesseract, WorkspaceAccess};
use tesseract_models::{LabelReader, SearchModel, Settings};
use tesseract_photos::PhotoFolder;
use tesseract_storage::SqliteStorage;

/// Mostly in English.
const RECORDS: &str = include_str!("../../../tests/search_quality/records.toml");
const QUESTIONS: &str = include_str!("../../../tests/search_quality/questions.toml");
const NEW_ITEMS: &str = include_str!("../../../tests/search_quality/new_items.toml");
const NEW_NOTES: &str = include_str!("../../../tests/search_quality/new_notes.toml");
/// As much Italian as English.
const MIXED_RECORDS: &str =
    include_str!("../../../tests/search_quality/mixed_languages/records.toml");
const MIXED_QUESTIONS: &str =
    include_str!("../../../tests/search_quality/mixed_languages/questions.toml");
const MIXED_NEW_ITEMS: &str =
    include_str!("../../../tests/search_quality/mixed_languages/new_items.toml");
/// As many as the web page shows.
const SIMILAR: usize = 3;
const HITS: usize = 10;
/// The share of right records among the hits that must count as close, and how many hits may.
const MIN_CLOSE_SHARE: f64 = 0.9;
const MAX_CLOSE: f64 = 5.0;

#[derive(Deserialize)]
struct TestRecord {
    text: String,
    context: Option<String>,
    /// Makes it an item. Empty if the place is unknown.
    place: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Group {
    minimum: f64,
    /// Each with the names of the records that are right, or nothing if none should be found.
    questions: Vec<(String, String)>,
}

#[tokio::test]
#[ignore = "downloads the model"]
async fn embedding_gemma_4_bit() {
    finds_the_right_record(SearchModel::EmbeddingGemma4Bit).await;
}

#[tokio::test]
#[ignore = "downloads the model"]
async fn embedding_gemma_8_bit() {
    finds_the_right_record(SearchModel::EmbeddingGemma8Bit).await;
}

async fn finds_the_right_record(model: SearchModel) {
    let directory = tempfile::tempdir().unwrap();
    let storage =
        SqliteStorage::open(&directory.path().join("test.db"), directory.path()).await.unwrap();
    let models = Settings {
        directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/models"),
        onnx_runtime: std::env::var_os("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH is set").into(),
        threads: 4,
    };
    let embedder = model.embedder(models.clone());
    let label_reader = Arc::new(LabelReader::new(models));
    let photos = PhotoFolder::new(directory.path().join("photos"), label_reader);
    let tesseract =
        Tesseract::open(Arc::new(storage), embedder, Vec::new(), None, Arc::new(photos))
            .await
            .unwrap();

    let mostly_english = Collection::save(&tesseract, "Ada", RECORDS).await;
    let mixed = Collection::save(&tesseract, "Grace", MIXED_RECORDS).await;
    let mut too_low = mostly_english.search(QUESTIONS).await;
    too_low.extend(mostly_english.similar_items(NEW_ITEMS).await);
    too_low.extend(mostly_english.similar_notes(NEW_NOTES).await);
    too_low.extend(mixed.search(MIXED_QUESTIONS).await);
    too_low.extend(mixed.similar_items(MIXED_NEW_ITEMS).await);
    assert!(too_low.is_empty(), "search got worse: {too_low:?}");
    mostly_english.check_close(QUESTIONS).await;
    mixed.check_close(MIXED_QUESTIONS).await;
}

/// The test records of one user.
struct Collection<'a> {
    tesseract: &'a Tesseract,
    accesses: [WorkspaceAccess; 1],
    ids: BTreeMap<String, RecordId>,
}

impl<'a> Collection<'a> {
    async fn save(tesseract: &'a Tesseract, user: &str, records: &str) -> Self {
        let user = tesseract.create_user(user).await.unwrap();
        let workspace = tesseract.workspaces(&user).await.unwrap().remove(0).workspace;
        let access = tesseract.open_workspace(&user, workspace.id).await.unwrap();

        let records: BTreeMap<String, TestRecord> = toml::from_str(records).unwrap();
        let mut ids = BTreeMap::new();
        for (name, TestRecord { text, context, place }) in records {
            let id = RecordId::generate();
            let mut stock = Vec::new();
            if let Some(path) = place {
                let place = match path.as_slice() {
                    [] => None,
                    path => Some(tesseract.place_named(&access, path).await.unwrap()),
                };
                stock.push(Stock { count: 1, place });
            }
            let draft = Draft { text, context, stock, photos: Vec::new() };
            tesseract.save(&access, id, draft).await.unwrap();
            ids.insert(name, id);
        }
        Self { tesseract, accesses: [access], ids }
    }

    async fn search(&self, questions: &str) -> Vec<String> {
        let ask = async |question: &str| self.tesseract.search(&self.accesses, question, 1).await;
        check(questions, &self.ids, ask).await
    }

    /// Hits that don't count as close are hidden at first.
    async fn check_close(&self, questions: &str) {
        let groups: BTreeMap<String, Group> = toml::from_str(questions).unwrap();
        let questions = Vec::from_iter(groups.into_values().flat_map(|group| group.questions));
        let (mut found, mut found_close, mut close_hits) = (0, 0, 0);
        for (question, expected) in &questions {
            let hits = self.tesseract.search(&self.accesses, question, HITS).await.unwrap();
            let close = self.tesseract.count_close(&hits);
            let is_right = |hit: &SearchHit| {
                expected.split_whitespace().any(|name| hit.record.id == self.ids[name])
            };
            found += usize::from(hits.iter().any(is_right));
            found_close += usize::from(hits[..close].iter().any(is_right));
            close_hits += close;
        }
        let share = found_close as f64 / found as f64;
        let average = close_hits as f64 / questions.len() as f64;
        println!("close: {found_close} of {found} right records, {average:.1} hits");
        assert!(share >= MIN_CLOSE_SHARE, "too many right records don't count as close");
        assert!(average <= MAX_CLOSE, "too many hits count as close");
    }

    async fn similar_items(&self, names: &str) -> Vec<String> {
        let ask =
            async |name: &str| self.tesseract.similar_items(&self.accesses, name, SIMILAR).await;
        check(names, &self.ids, ask).await
    }

    async fn similar_notes(&self, texts: &str) -> Vec<String> {
        let ask =
            async |text: &str| self.tesseract.similar_notes(&self.accesses, text, SIMILAR).await;
        check(texts, &self.ids, ask).await
    }
}

/// Returns the groups in which too few questions found one of the right records.
async fn check(
    groups: &str,
    ids: &BTreeMap<String, RecordId>,
    ask: impl AsyncFn(&str) -> Result<Vec<SearchHit>>,
) -> Vec<String> {
    let groups: BTreeMap<String, Group> = toml::from_str(groups).unwrap();
    let mut too_low = Vec::new();
    for (name, Group { minimum, questions }) in groups {
        let mut found = 0;
        for (question, expected) in &questions {
            let hits = ask(question).await.unwrap();
            let is_right = |hit: &SearchHit| {
                expected.split_whitespace().any(|name| hit.record.id == ids[name])
            };
            if hits.iter().any(is_right) || (hits.is_empty() && expected.is_empty()) {
                found += 1;
            } else {
                println!("  {question} -> {:?}", hits.first().map(|hit| &hit.record.text));
            }
        }
        println!("{name}: {found} of {}", questions.len());
        if f64::from(found) < minimum * questions.len() as f64 {
            too_low.push(name);
        }
    }
    too_low
}
